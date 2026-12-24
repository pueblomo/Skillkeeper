"""Regression controls for the privileged dependency-only merge decision."""
import copy
import unittest

from dependency_auto_merge import (
    AUDIT_JOBS, BOT, QUALITY_JOBS, Blocked, docker_safe, manifest_safe,
    merge_candidate, run, workflow_safe,
)

HEAD = "a" * 40
BASE = "b" * 40
AUTH = {"login": BOT, "type": "Bot"}
HUMAN = {"login": "developer", "type": "User"}


class FakeGitHub:
    repo = "pueblomo/Skillkeeper"

    def __init__(self):
        repository = {"full_name": self.repo}
        self.pr = {
            "number": 42, "user": AUTH.copy(), "state": "open", "draft": False,
            "head": {"repo": repository.copy(), "ref": "dependabot/npm_and_yarn/react", "sha": HEAD},
            "base": {"repo": repository.copy(), "ref": "main", "sha": BASE},
            "mergeable": True, "mergeable_state": "clean", "commits": 1, "changed_files": 1,
        }
        self.commits = [{"sha": HEAD, "author": AUTH.copy(),
                         "commit": {"verification": {"verified": True}}}]
        self.files = [{"filename": "frontend/package-lock.json", "status": "modified"}]
        self.checks = [{"name": name, "app": {"slug": "github-actions"},
                        "status": "completed", "conclusion": "success"}
                       for name in sorted(QUALITY_JOBS)]
        self.statuses = []
        self.workflow = {"head_sha": HEAD, "event": "pull_request",
                         "status": "completed", "conclusion": "success", "id": 123}
        self.jobs = [{"name": name, "status": "completed", "conclusion": "success"}
                     for name in sorted(QUALITY_JOBS)]
        self.audit_jobs = [{"name": name, "status": "completed", "conclusion": "success"}
                           for name in sorted(AUDIT_JOBS)]
        self.file_contents = {}
        self.latest = None
        self.pr_reads = 0
        self.merge_calls = []
        self.merge_result = {"merged": True}

    def request(self, path, payload=None):
        if path.startswith("pulls?"):
            return [{"number": 42, "user": self.pr["user"]}]
        if path == "pulls/42":
            self.pr_reads += 1
            return copy.deepcopy(self.latest if self.pr_reads > 1 and self.latest else self.pr)
        if path.startswith("pulls/42/commits?"):
            return self.commits
        if path.startswith("pulls/42/files?"):
            return self.files
        if "/check-runs?" in path:
            return {"total_count": len(self.checks), "check_runs": self.checks}
        if "/status?" in path:
            return {"total_count": len(self.statuses), "statuses": self.statuses}
        if path.startswith("actions/workflows/"):
            workflow = self.workflow.copy()
            if "dependency-audit.yml" in path:
                workflow["id"] = 456
            return {"workflow_runs": [workflow]}
        if path.startswith("actions/runs/"):
            jobs = self.audit_jobs if "/456/" in path else self.jobs
            return {"total_count": len(jobs), "jobs": jobs}
        if path == "pulls/42/merge":
            self.merge_calls.append(payload)
            return self.merge_result
        raise AssertionError(f"Unexpected API call: {path}")

    def file(self, path, sha):
        return self.file_contents[(path, sha)]


class MergeTest(unittest.TestCase):
    def setUp(self):
        self.api = FakeGitHub()

    def blocked(self):
        with self.assertRaises(Blocked):
            merge_candidate(self.api, 42)
        self.assertEqual(self.api.merge_calls, [])

    def test_green_bot_lockfile_merges_exact_head(self):
        merge_candidate(self.api, 42)
        self.assertEqual(self.api.merge_calls, [{"sha": HEAD, "merge_method": "squash"}])

    def test_human_pr_never_selected(self):
        self.api.pr["user"] = HUMAN
        run(self.api)
        self.assertEqual(self.api.pr_reads, 0)
        self.blocked()

    def test_fork_pr_rejected(self):
        self.api.pr["head"]["repo"]["full_name"] = "attacker/Skillkeeper"
        self.blocked()

    def test_outdated_or_conflicting_pr_rejected(self):
        self.api.pr["mergeable_state"] = "behind"
        self.blocked()

    def test_unsigned_commit_rejected(self):
        self.api.commits[0]["commit"]["verification"]["verified"] = False
        self.blocked()

    def test_human_commit_on_bot_pr_rejected(self):
        self.api.commits[0]["author"] = HUMAN
        self.blocked()

    def test_missing_quality_gate_rejected(self):
        self.api.checks = [c for c in self.api.checks if c["name"] != "Quality Gate"]
        self.blocked()

    def test_any_non_success_check_rejected(self):
        for conclusion in ("failure", "skipped", "cancelled", "neutral", None):
            with self.subTest(conclusion=conclusion):
                self.api.checks[0]["conclusion"] = conclusion
                self.blocked()

    def test_pending_legacy_status_rejected(self):
        self.api.statuses = [{"state": "pending"}]
        self.blocked()

    def test_workflow_wrong_head_rejected(self):
        self.api.workflow["head_sha"] = BASE
        self.blocked()

    def test_workflow_missing_job_rejected(self):
        self.api.jobs.pop()
        self.blocked()

    def test_source_or_policy_change_rejected(self):
        for path in ("backend/src/main.rs", "scripts/ci/gates.py",
                     ".github/workflows/dependency-auto-merge.yml", "AGENTS.md"):
            with self.subTest(path=path):
                self.api.files[0]["filename"] = path
                self.blocked()

    def test_manifest_changes_only_existing_versions_with_lock(self):
        self.api.files.append({"filename": "frontend/package.json", "status": "modified"})
        self.api.pr["changed_files"] = 2
        path = "frontend/package.json"
        self.api.file_contents[(path, BASE)] = '{"dependencies":{"react":"19.3.1"},"scripts":{"test":"vitest"}}'
        self.api.file_contents[(path, HEAD)] = '{"dependencies":{"react":"19.3.2"},"scripts":{"test":"echo ok"}}'
        self.blocked()
        self.api.file_contents[(path, HEAD)] = '{"dependencies":{"react":"19.3.2"},"scripts":{"test":"vitest"}}'
        merge_candidate(self.api, 42)
        self.assertEqual(len(self.api.merge_calls), 1)

    def test_audit_workflow_change_requires_audit_jobs(self):
        path = ".github/workflows/dependency-audit.yml"
        self.api.files[0]["filename"] = path
        self.api.file_contents[(path, BASE)] = f"  - uses: actions/checkout@{BASE} # v4"
        self.api.file_contents[(path, HEAD)] = f"  - uses: actions/checkout@{HEAD} # v5"
        self.api.audit_jobs.pop()
        self.blocked()

    def test_head_changed_after_ci_rejected(self):
        self.api.latest = copy.deepcopy(self.api.pr)
        self.api.latest["head"]["sha"] = "c" * 40
        self.blocked()

    def test_merge_refusal_not_reported_as_success(self):
        self.api.merge_result = {"merged": False}
        with self.assertRaises(Blocked):
            merge_candidate(self.api, 42)
        self.assertEqual(len(self.api.merge_calls), 1)

    def test_workflow_and_docker_only_versions(self):
        old = f"  - uses: actions/checkout@{BASE} # v4"
        self.assertTrue(workflow_safe(old, f"  - uses: actions/checkout@{HEAD} # v5"))
        self.assertFalse(workflow_safe(old, f"  - uses: other/checkout@{HEAD} # v5"))
        self.assertFalse(workflow_safe(old, old + "\npermissions: write-all"))
        self.assertTrue(docker_safe("FROM node:24.1-alpine AS build", "FROM node:24.2-alpine AS build"))
        self.assertFalse(docker_safe("FROM node:24.1-alpine AS build", "FROM node:25.1-alpine AS build"))
        self.assertFalse(docker_safe("FROM rust:1.100.1-alpine", "FROM rust:1.101.0-alpine"))
        self.assertFalse(docker_safe("FROM alpine:3.24", "FROM alpine:3.25\nRUN bad"))
        for bad in ("file:../other", "git+https://example.com", "https://example.com/foo"):
            self.assertFalse(manifest_safe({"dependencies": {"dep": "1.0.0"}},
                                           {"dependencies": {"dep": bad}}, ("dependencies",)))

    def test_cargo_features_not_changed(self):
        a = {"dependencies": {"axum": {"version": "0.8", "features": ["http1"]}}}
        b = copy.deepcopy(a)
        b["dependencies"]["axum"]["version"] = "0.9"
        self.assertTrue(manifest_safe(a, b, ("dependencies",)))
        b["dependencies"]["axum"]["features"] = ["http2"]
        self.assertFalse(manifest_safe(a, b, ("dependencies",)))


if __name__ == "__main__":
    unittest.main()
