#!/usr/bin/env python3
"""Fail-closed quality gates. Standard library only, no project dependencies."""
from __future__ import annotations

import hashlib
import json
import re
import sys
from pathlib import Path


# Owner-reviewed narrow exception: only this exact trusted-main workflow.
AUTO_MERGE_WORKFLOW_SHA256 = "e7277aac9bfa109ba11683433e610643719e4afe31e741c4f84bab4a3a561615"
AUTO_MERGE_SCRIPT_SHA256 = "1bd325de82f7c60c497d06de8e18bae08b553cea99e8fce6ffcad16c8d5120ab"


class GateFailure(ValueError):
    """A missing or unacceptable quality signal."""


def require(paths: list[str], root: Path = Path(".")) -> None:
    missing = [p for p in paths if not (root / p).is_file()
               or (root / p).stat().st_size == 0]
    if missing:
        raise GateFailure("Missing required non-empty inputs (bootstrap incomplete): "
                          + ", ".join(missing))


def read_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        raise GateFailure(f"Missing/invalid JSON report: {path}") from exc
    if not isinstance(data, dict):
        raise GateFailure(f"Expected JSON object: {path}")
    return data


def coverage(report: Path) -> None:
    summary = read_json(report)
    totals = summary.get("total")
    if not isinstance(totals, dict):
        raise GateFailure("Missing aggregate coverage totals")
    if not any(key != "total" for key in summary):
        raise GateFailure("No per-file source coverage in report")
    thresholds = {"lines": 80, "statements": 80, "functions": 75, "branches": 75}
    for metric, minimum in thresholds.items():
        row = totals.get(metric)
        if not isinstance(row, dict):
            raise GateFailure(f"Missing coverage metric: {metric}")
        total, covered = row.get("total"), row.get("covered")
        if (type(total) is not int or type(covered) is not int
                or total < 0 or covered < 0 or covered > total):
            raise GateFailure(f"Invalid coverage counts for {metric}")
        # A truly branchless/functionless source may have a zero denominator.
        # Lines/statements must contain executable source.
        if total == 0:
            if metric in ("lines", "statements"):
                raise GateFailure(f"No instrumented {metric}")
            print(f"{metric}: not applicable (0 instrumented)")
            continue
        actual = 100 * covered / total
        print(f"{metric}: {actual:.2f}% (required {minimum}%)")
        if 100 * covered < minimum * total:
            raise GateFailure(f"Insufficient {metric} coverage")


def sarif(directory: Path) -> None:
    reports = sorted(directory.rglob("*.sarif"))
    if not reports:
        raise GateFailure(f"No SARIF report in {directory}")
    run_count = 0
    findings = []
    for path in reports:
        data = read_json(path)
        runs = data.get("runs")
        if not isinstance(runs, list) or not runs:
            raise GateFailure(f"No SARIF analysis runs in {path.name}")
        for run in runs:
            run_count += 1
            if not isinstance(run, dict):
                raise GateFailure("Malformed SARIF run")
            invocations = run.get("invocations", [])
            for invocation in invocations:
                if invocation.get("executionSuccessful") is False:
                    raise GateFailure("SARIF tool execution did not succeed")
            driver = run.get("tool", {}).get("driver", {})
            rules = {rule["id"]: rule for rule in driver.get("rules", []) if "id" in rule}
            for extension in run.get("tool", {}).get("extensions", []):
                rules.update({rule["id"]: rule for rule in extension.get("rules", [])
                              if "id" in rule})
            results = run.get("results")
            if not isinstance(results, list):
                raise GateFailure("Missing SARIF results array")
            for result in results:
                rule_id = result.get("ruleId")
                rule = rules.get(rule_id, {})
                if not rule and isinstance(result.get("ruleIndex"), int):
                    idx = result["ruleIndex"]
                    driver_rules = driver.get("rules", [])
                    if 0 <= idx < len(driver_rules):
                        rule = driver_rules[idx]
                if not rule:
                    raise GateFailure(f"SARIF has result without rule metadata: {rule_id}")
                props = rule.get("properties", {})
                score = props.get("security-severity")
                level = result.get("level", rule.get("defaultConfiguration", {}).get("level", "warning"))
                high_security = False
                if score is not None:
                    try:
                        numeric = float(score)
                    except (ValueError, TypeError) as exc:
                        raise GateFailure(f"Invalid security severity: {rule_id}") from exc
                    if not 0 <= numeric <= 10:
                        raise GateFailure(f"Out-of-range severity: {rule_id}")
                    high_security = numeric >= 7.0
                elif "security" in props.get("tags", []):
                    raise GateFailure(f"Security result has no severity: {rule_id}")
                if high_security or level == "error":
                    findings.append(f"{rule_id or rule.get('id')} (score={score}, level={level})")
                elif score is not None:
                    print(f"Review non-blocking finding: {rule_id} (security severity={score})")
    if findings:
        raise GateFailure("Blocking static-analysis findings: " + "; ".join(findings))
    print(f"Validated {run_count} SARIF analysis run(s), no blocking results.")


def image(user: str, size: str) -> None:
    if re.fullmatch(r"[1-9][0-9]*(?::[0-9]+)?", user) is None:
        raise GateFailure("Image must declare a nonzero numeric USER (UID[:GID])")
    try:
        size_bytes = int(size)
    except ValueError as exc:
        raise GateFailure("Invalid image size") from exc
    if size_bytes <= 0 or size_bytes > 100 * 1024 * 1024:
        raise GateFailure(f"Image exceeds 100 MiB unpacked budget: {size_bytes} bytes")
    print(f"Image USER={user}, size={size_bytes / 1024 / 1024:.2f} MiB")


def policy(root: Path = Path(".")) -> None:
    require(["AGENTS.md", ".github/CODEOWNERS",
             ".github/workflows/quality-gates.yml", "docs/engineering/quality-gates.md"], root)
    workflows = sorted((root / ".github/workflows").glob("*.y*ml"))
    for path in workflows:
        source = path.read_text(encoding="utf-8")
        for value in re.findall(r"^\s*(?:-\s*)?uses:\s*([^#\n]+)", source, re.MULTILINE):
            ref = value.strip().strip("'\"")
            if not ref.startswith("./") and not re.fullmatch(r"[^\s@]+@[0-9a-f]{40}", ref):
                raise GateFailure(f"Unpinned action or reusable workflow in {path}: {ref}")
        trusted_merge = path.relative_to(root).as_posix() == ".github/workflows/dependency-auto-merge.yml"
        if trusted_merge:
            require(["scripts/ci/dependency_auto_merge.py"], root)
            if hashlib.sha256(path.read_bytes()).hexdigest() != AUTO_MERGE_WORKFLOW_SHA256:
                raise GateFailure("Auto-merge workflow changed; separate owner review required")
            if hashlib.sha256((root / "scripts/ci/dependency_auto_merge.py").read_bytes()).hexdigest() != AUTO_MERGE_SCRIPT_SHA256:
                raise GateFailure("Auto-merge evaluator changed; separate owner review required")
        if not trusted_merge and re.search(r"^\s*contents\s*:\s*write\b", source, re.MULTILINE):
            raise GateFailure(f"Disallowed contents write permission in {path}")
        for forbidden in (r"^\s*(?:-\s*)?continue-on-error\s*:",
                          r"^\s*pull_request_target\s*:",
                          r"^\s*(?:pull-requests|security-events|actions|packages|id-token)\s*:\s*write\b",
                          r"\|\|\s*true(?:\s|$)"):
            if re.search(forbidden, source, re.MULTILINE):
                raise GateFailure(f"Disallowed workflow bypass or permission in {path}: {forbidden}")
        if re.search(r"uses:\s*actions/checkout@", source) and re.search(
                r"persist-credentials:\s*true", source):
            raise GateFailure(f"Checkout persists credentials in {path}")
    main = (root / ".github/workflows/quality-gates.yml").read_text(encoding="utf-8")
    if "name: Quality Gate\n" not in main or "needs: [policy, backend, frontend, sast, browser, image]" not in main:
        raise GateFailure("Aggregate required check or mandatory job set changed")
    # Verify repository-relative Markdown document references.
    documents = [root / "README.md", *sorted((root / "docs").rglob("*.md"))]
    for path in documents:
        for target in re.findall(r"\]\(([^\s)]+\.md)(?:#[^)]*)?\)", path.read_text(encoding="utf-8")):
            if target.startswith(("http://", "https://", "mailto:")):
                continue
            if not (path.parent / target).is_file():
                raise GateFailure(f"Broken documentation link: {path}: {target}")
    print(f"Policy passed; {len(workflows)} workflow(s), {len(documents)} Markdown document(s).")


def main(argv: list[str]) -> int:
    try:
        match argv:
            case ["require", *paths] if paths:
                require(paths)
            case ["coverage", report]:
                coverage(Path(report))
            case ["sarif", directory]:
                sarif(Path(directory))
            case ["image", user, size]:
                image(user, size)
            case ["policy"]:
                policy()
            case _:
                raise GateFailure("Usage: gates.py require PATH... | coverage REPORT | sarif DIR | image USER SIZE | policy")
    except (GateFailure, OSError, TypeError, KeyError) as exc:
        print(f"QUALITY GATE FAILED: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
