#!/usr/bin/env python3
"""Merge only authentic, green, dependency-only Dependabot PRs.

Invoked exclusively from trusted main with a short-lived GitHub token.
Untrusted PR content is treated strictly as data; never executed.
"""
from __future__ import annotations

import base64
import json
import os
import re
import subprocess
import sys
import tomllib

BOT = "dependabot[bot]"
SHA = re.compile(r"[0-9a-f]{40}")
VERSION = re.compile(r"[~^]?[0-9]+(?:\.[0-9]+){0,2}(?:-[0-9A-Za-z.-]+)?")
LOCKFILES = {"backend/Cargo.lock", "frontend/package-lock.json"}
MANIFESTS = {"backend/Cargo.toml": "backend/Cargo.lock",
             "frontend/package.json": "frontend/package-lock.json"}
WORKFLOWS = {".github/workflows/quality-gates.yml", ".github/workflows/dependency-audit.yml"}
ALLOWED = LOCKFILES | MANIFESTS.keys() | WORKFLOWS | {"Dockerfile"}
QUALITY_JOBS = {
    "Repository policy and secrets", "Rust quality, tests and dependencies",
    "TypeScript quality, tests and dependencies", "CodeQL (rust)",
    "CodeQL (javascript-typescript)", "Browser integration tests",
    "Container build, vulnerability scan and smoke test", "Quality Gate",
}
AUDIT_JOBS = {"Audit locked Rust dependencies", "Audit locked npm dependencies",
              "Rebuild and audit container dependencies"}


class Blocked(ValueError):
    """Missing or unacceptable evidence; leave the pull request open."""


class ApiError(RuntimeError):
    """Transport failure; fail the workflow rather than silently ignoring it."""


def need(condition, reason):
    if not condition:
        raise Blocked(reason)


def bot(user):
    return isinstance(user, dict) and user.get("login") == BOT and user.get("type") == "Bot"


class GitHub:
    def __init__(self, repo):
        need(re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo), "invalid repository")
        self.repo = repo

    def request(self, path, payload=None):
        command = ["gh", "api", f"repos/{self.repo}/{path}",
                   "-H", "X-GitHub-Api-Version: 2022-11-28"]
        if payload is not None:
            command += ["--method", "PUT", "--input", "-"]
        response = subprocess.run(command,
                                  input=json.dumps(payload) if payload is not None else None,
                                  text=True, capture_output=True, timeout=60, check=False)
        # Never echo third-party text or a credential-bearing command.
        if response.returncode != 0:
            raise ApiError("GitHub API refused or unavailable")
        return json.loads(response.stdout)

    def file(self, path, sha):
        data = self.request(f"contents/{path}?ref={sha}")
        need(data.get("type") == "file" and data.get("encoding") == "base64",
             "missing file content")
        return base64.b64decode(data["content"]).decode("utf-8")


def identity(pr, repo):
    need(pr.get("state") == "open" and pr.get("draft") is False and bot(pr.get("user")),
         "not an open Dependabot PR")
    head, base = pr["head"], pr["base"]
    need(head["repo"]["full_name"] == base["repo"]["full_name"] == repo
         and head["ref"].startswith("dependabot/") and base["ref"] == "main",
         "unexpected source or target branch")
    need(SHA.fullmatch(head["sha"]) and SHA.fullmatch(base["sha"]), "invalid commit SHA")
    need(pr.get("mergeable") is True and pr.get("mergeable_state") == "clean",
         "not clean/up to date or checks pending")
    return head["sha"], base["sha"]


def version_only(old, new):
    if old == new:
        return True
    if isinstance(old, str) and isinstance(new, str):
        return bool(VERSION.fullmatch(old) and VERSION.fullmatch(new))
    if isinstance(old, dict) and isinstance(new, dict):
        old, new = old.copy(), new.copy()
        a, b = old.pop("version", None), new.pop("version", None)
        return old == new and isinstance(a, str) and isinstance(b, str) and version_only(a, b)
    return False


def manifest_safe(old, new, sections):
    old, new = old.copy(), new.copy()
    for section in sections:
        a, b = old.pop(section, {}), new.pop(section, {})
        if not isinstance(a, dict) or not isinstance(b, dict) or a.keys() != b.keys():
            return False
        if not all(version_only(a[key], b[key]) for key in a):
            return False
    return old == new


def workflow_safe(old, new):
    # Same action repository, no new actions or changes to commands/permissions.
    pattern = re.compile(r"(\s*(?:-\s*)?uses:\s*[^\s@]+@)[0-9a-f]{40}(?:\s*#\s*[vV]?[0-9][0-9A-Za-z.+_-]*)?\s*")
    def normalize(source):
        return [pattern.fullmatch(line).group(1) if pattern.fullmatch(line) else line
                for line in source.splitlines(keepends=False)]
    return normalize(old) == normalize(new)


def docker_safe(old, new):
    # Rust compiler and Node major remain coordinated, all build commands unchanged.
    pattern = re.compile(r"FROM (node|alpine):([0-9][0-9A-Za-z.-]*)( AS [A-Za-z0-9_-]+)?")
    def normalize(source):
        rows = []
        for line in source.splitlines():
            match = pattern.fullmatch(line)
            if match and (match[1] == "alpine" or match[2].startswith("24.")):
                rows.append(f"FROM {match[1]}:<version>{match[3] or ''}")
            else:
                rows.append(line)
        return rows
    return normalize(old) == normalize(new)


def changed_files(api, pr, head, base):
    files = api.request(f"pulls/{pr['number']}/files?per_page=100")
    need(0 < len(files) == pr["changed_files"] <= 100, "incomplete changed-file list")
    paths = {f["filename"] for f in files}
    need(paths <= ALLOWED and len(paths) == len(files)
         and all(f["status"] == "modified" for f in files),
         "changes outside dependency-only allowlist")
    for path in paths - LOCKFILES:
        old, new = api.file(path, base), api.file(path, head)
        if path in MANIFESTS:
            need(MANIFESTS[path] in paths, "manifest update without lockfile")
            if path.endswith(".json"):
                valid = manifest_safe(json.loads(old), json.loads(new),
                                      ("dependencies", "devDependencies", "optionalDependencies"))
            else:
                valid = manifest_safe(tomllib.loads(old), tomllib.loads(new),
                                      ("dependencies", "dev-dependencies", "build-dependencies"))
        elif path in WORKFLOWS:
            valid = workflow_safe(old, new)
        else:
            valid = docker_safe(old, new)
        need(valid, "change is not limited to dependency versions")
    return paths


def checks_green(api, head, paths):
    result = api.request(f"commits/{head}/check-runs?filter=latest&per_page=100")
    checks = result["check_runs"]
    need(0 < len(checks) == result["total_count"] <= 100, "missing or incomplete checks")
    need(all(c["status"] == "completed" and c["conclusion"] == "success" for c in checks),
         "at least one check is not successful")
    names = {c["name"] for c in checks if c["app"]["slug"] == "github-actions"}
    need(QUALITY_JOBS <= names, "missing mandatory Quality Gate jobs")
    statuses = api.request(f"commits/{head}/status?per_page=100")
    need(len(statuses["statuses"]) == statuses["total_count"] <= 100
         and all(s["state"] == "success" for s in statuses["statuses"]),
         "at least one legacy status is missing or not successful")
    required = [("quality-gates.yml", QUALITY_JOBS)]
    if ".github/workflows/dependency-audit.yml" in paths:
        required.append(("dependency-audit.yml", AUDIT_JOBS))
    for workflow, jobs in required:
        runs = api.request(f"actions/workflows/{workflow}/runs?head_sha={head}&event=pull_request&per_page=1")
        need(bool(runs["workflow_runs"]), "missing required workflow run")
        run = runs["workflow_runs"][0]
        need(run["head_sha"] == head and run["event"] == "pull_request"
             and run["status"] == "completed" and run["conclusion"] == "success",
             "required workflow did not succeed on exact head")
        need(type(run["id"]) is int and run["id"] > 0, "invalid workflow run ID")
        report = api.request(f"actions/runs/{run['id']}/jobs?filter=latest&per_page=100")
        listed = report["jobs"]
        need(0 < len(listed) == report["total_count"] <= 100
             and jobs <= {job["name"] for job in listed}
             and all(j["status"] == "completed" and j["conclusion"] == "success" for j in listed),
             "missing or non-successful workflow job")


def merge_candidate(api, number):
    need(type(number) is int and number > 0, "invalid PR number")
    pr = api.request(f"pulls/{number}")
    need(pr["number"] == number, "unexpected PR number")
    head, base = identity(pr, api.repo)
    commits = api.request(f"pulls/{number}/commits?per_page=100")
    need(0 < len(commits) == pr["commits"] <= 100 and commits[-1]["sha"] == head
         and all(bot(c["author"]) and c["commit"]["verification"]["verified"] is True
                 for c in commits), "unverified or non-Dependabot commit")
    paths = changed_files(api, pr, head, base)
    checks_green(api, head, paths)
    # GitHub's protected-branch checks still apply; refuse a changed head or base.
    latest = api.request(f"pulls/{number}")
    need(identity(latest, api.repo) == (head, base), "PR changed during evaluation")
    result = api.request(f"pulls/{number}/merge", {"sha": head, "merge_method": "squash"})
    need(result.get("merged") is True, "merge declined by GitHub")
    print(f"PR #{number}: merged verified dependency update")


def run(api):
    candidates = api.request("pulls?state=open&base=main&per_page=100&sort=created&direction=asc")
    for pr in candidates:
        if not bot(pr.get("user")):
            continue
        number = pr["number"]
        try:
            merge_candidate(api, number)
        except Blocked as exc:
            print(f"PR #{number}: left open ({exc})")
        else:
            # One at a time; other PRs must be rebased and pass the new base checks.
            return


def main():
    try:
        need(os.environ.get("GITHUB_REF") == "refs/heads/main", "not on trusted main")
        run(GitHub(os.environ["GITHUB_REPOSITORY"]))
    except (Blocked, ApiError, KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError):
        print("Dependency auto-merge failed closed; check repository/API state.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
