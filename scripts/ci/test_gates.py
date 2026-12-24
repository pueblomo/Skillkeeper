"""Positive and negative controls for local quality gate evaluators."""
import json
import tempfile
import unittest
from pathlib import Path

from gates import GateFailure, coverage, image, policy, require, sarif


class GatesTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def test_require_missing_file_is_failure(self):
        with self.assertRaises(GateFailure):
            require(["missing.txt"], self.root)
        (self.root / "present.txt").write_text("real input", encoding="utf-8")
        require(["present.txt"], self.root)

    def test_coverage_fails_below_threshold_even_if_report_claims_100_percent(self):
        report = self.root / "coverage.json"
        totals = {metric: {"total": 100, "covered": 79, "pct": 100}
                  for metric in ("lines", "statements", "functions", "branches")}
        report.write_text(json.dumps({"total": totals, "src/app.ts": totals}))
        with self.assertRaises(GateFailure):
            coverage(report)
        for metric in totals:
            totals[metric]["covered"] = 80
        report.write_text(json.dumps({"total": totals, "src/app.ts": totals}))
        coverage(report)

    def test_empty_coverage_fails(self):
        report = self.root / "coverage.json"
        report.write_text(json.dumps({"total": {}}))
        with self.assertRaises(GateFailure):
            coverage(report)

    def test_sarif_missing_report_fails(self):
        with self.assertRaises(GateFailure):
            sarif(self.root)

    def test_sarif_security_severity_blocks_warning_level_finding(self):
        path = self.root / "result.sarif"
        run = {"tool": {"driver": {"rules": [{"id": "test/security",
               "properties": {"security-severity": "8.0"}}]}},
               "results": [{"ruleId": "test/security", "level": "warning"}]}
        path.write_text(json.dumps({"runs": [run]}))
        with self.assertRaises(GateFailure):
            sarif(self.root)
        run["results"] = []
        path.write_text(json.dumps({"runs": [run]}))
        sarif(self.root)

    def test_policy_rejects_unpinned_action(self):
        for name in ("AGENTS.md", ".github/CODEOWNERS",
                     "docs/engineering/quality-gates.md", "README.md"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("test", encoding="utf-8")
        workflow = self.root / ".github/workflows/quality-gates.yml"
        workflow.parent.mkdir(parents=True, exist_ok=True)
        baseline = ("name: Quality Gate\n"
                    "needs: [policy, backend, frontend, sast, browser, image]\n"
                    "steps:\n"
                    "  - uses: actions/checkout@")
        workflow.write_text(baseline + "v4\n", encoding="utf-8")
        with self.assertRaises(GateFailure):
            policy(self.root)
        workflow.write_text(baseline + "a" * 40 + "\n", encoding="utf-8")
        policy(self.root)
        workflow.write_text(baseline + "a" * 40 + "\n    continue-on-error: true\n",
                            encoding="utf-8")
        with self.assertRaises(GateFailure):
            policy(self.root)

    def test_write_permission_only_in_exact_trusted_merge_workflow(self):
        for name in ("AGENTS.md", ".github/CODEOWNERS",
                     "docs/engineering/quality-gates.md", "README.md",
                     "scripts/ci/dependency_auto_merge.py"):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("test", encoding="utf-8")
        folder = self.root / ".github/workflows"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "quality-gates.yml").write_text(
            "name: Quality Gate\nneeds: [policy, backend, frontend, sast, browser, image]\n")
        source = (Path(__file__).resolve().parents[2] /
                  ".github/workflows/dependency-auto-merge.yml").read_bytes()
        evaluator = self.root / "scripts/ci/dependency_auto_merge.py"
        script = Path(__file__).with_name("dependency_auto_merge.py").read_bytes()
        evaluator.write_bytes(script)
        trusted = folder / "dependency-auto-merge.yml"
        trusted.write_bytes(source)
        policy(self.root)
        trusted.write_bytes(source + b"# unreviewed change\n")
        with self.assertRaises(GateFailure):
            policy(self.root)
        trusted.write_bytes(source)
        evaluator.write_bytes(script + b"# unreviewed evaluator change\n")
        with self.assertRaises(GateFailure):
            policy(self.root)
        evaluator.write_bytes(script)
        other = folder / "other.yml"
        for permission in ("contents", "pull-requests"):
            other.write_text(f"permissions:\n  {permission}: write\n")
            with self.assertRaises(GateFailure):
                policy(self.root)

    def test_image_root_or_oversize_fails(self):
        image("10001:10001", "104857600")
        for user, size in (("", "100"), ("0:0", "100"),
                           ("root", "100"), ("10001", "104857601")):
            with self.subTest(user=user, size=size), self.assertRaises(GateFailure):
                image(user, size)


if __name__ == "__main__":
    unittest.main()
