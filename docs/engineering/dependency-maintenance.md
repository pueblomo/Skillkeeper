# Automated dependency maintenance

Skillkeeper uses GitHub-hosted Dependabot and GitHub Actions, with no updater services or credentials required on the self-hosted application. The repository owner authorizes restricted automatic dependency merges and retains authority over application releases, policy and other changes.

## Automatic version updates

[Dependabot configuration](../../.github/dependabot.yml) checks the following every Monday, starting at 06:00 Europe/Berlin, and raises pull requests against the default branch:

| Ecosystem | Directory | Update approach |
| --- | --- | --- |
| Cargo | `/backend` | Direct/transitive dependencies, grouped patch releases; other versions individually |
| npm | `/frontend` | React and Vite/Vitest compatible updates grouped; other patches grouped, major versions receive individual PRs |
| Docker | `/` | Base/build image tags; Node remains on major 24; Rust builder upgrade coordinated with the compiler pin |
| GitHub Actions | `/` | Action references including pinned commit SHAs; grouped patches, separate major/minor updates |

Routine releases wait seven days before consideration to reduce immediate exposure to newly published packages. That cooldown does not apply to Dependabot security updates. Security fixes may involve transitive dependencies or breaking changes and are evaluated by the mandatory gates rather than blindly grouped or skipped. Enable Dependabot alerts and security updates in repository Settings → Advanced Security (or Security and quality); those repository settings are distinct from the version-update configuration. Security update availability depends on the ecosystem and GitHub advisory coverage.

Rust compiler upgrades are deliberately coordinated across `rust-toolchain.toml`, `Dockerfile`, commands in both CI workflows and relevant documentation. Node major upgrades also require coordinated compatibility review. Do not suppress a compiler/base-image security issue: open a dedicated remediation PR when notified. The existing pinned image tags are pulled freshly at build time.

## Daily vulnerability audit

The [Dependency Audit workflow](../../.github/workflows/dependency-audit.yml) runs daily at 03:17 UTC, can be dispatched manually, and executes when its configuration is modified in a pull request. It independently audits the checked-in Cargo lockfile (RustSec), the complete npm lockfile (including development dependencies), and an image rebuilt with `docker build --pull` (Grype). The same blocking thresholds and non-root/size checks used by the mandatory Quality Gate apply here; scanner or input failures fail the job. The audit never rewrites lockfiles, publishes images, accesses a deployed host, adds scanner exceptions, or merges PRs. A successful rebuilt-image scan is not a scan of a previously deployed image.

## Review and merge process

- Dependabot creates update PRs; the existing full [Quality Gates](quality-gates.md) workflow runs on every PR, including Dependabot PRs.
- [Dependency Auto-Merge](../../.github/workflows/dependency-auto-merge.yml) runs after successful PR Quality Gates or Dependency Audit runs, hourly as a retry, and on manual dispatch. The workflow loads the merge evaluator from the immutable trusted main revision, not the PR branch. No candidate code, artifact or cache is executed by the privileged workflow.
- Only open non-draft same-repository Dependabot PRs into main, with verified bot-authored commits and an up-to-date, clean merge state, qualify. Only existing lockfiles, dependency-version changes to existing manifests with lockfile updates, routine Docker base-image versions, and pinned action reference updates to the existing read-only workflows are allowed. Changes to build commands, scripts, permissions, source code, the merger, or coordinated Rust/Node toolchain migrations require owner review.
- Every reported check run and legacy status must be successful, including all eight mandatory Quality Gates jobs and the aggregate `Quality Gate`; the authoritative workflow and its latest jobs must succeed for the exact PR head. An audit workflow change must also pass its three audit jobs. Missing, failed, canceled, skipped, neutral or pending signals block automation.
- A single SHA-guarded squash merge is requested via the GitHub API using the job-scoped `GITHUB_TOKEN` (`contents: write`, read-only PR/check/status/Actions access). The existing required check, strict up-to-date rule and all restrictions remain enforced by GitHub; no PAT, admin bypass, direct push or repository-level auto-merge switch is required. Each run merges at most one PR; other PRs must rebase and pass CI again. If GitHub declines a merge, leave the PR open for retry or owner review. The only write-permission exception in the repository policy is the reviewed workflow and evaluator fingerprints.
- Patch, minor and major updates within these constraints are eligible. Breaking changes, non-version edits, unsigned or human-amended updates, and other exceptional PRs stay open for manual handling. Green checks reduce risk but do not prove upstream supply-chain integrity or full compatibility. Fix failing checks without weakening them; track urgent security blockers.
- Deployment remains separate. These workflows do not restart or automatically upgrade a running Mac mini installation. Merges using the built-in Actions token do not generally trigger another push workflow; the mandatory PR gate has already run, and the independent scheduled audit continues. Versioned publication and safe deployment/rollback with persistent SQLite data belong to later release work.

GitHub's Dependabot status is available under Insights → Dependency graph → Dependabot, and audit results under Actions. A schedule begins once the configuration is merged into the default branch. The owner should verify the first scheduled runs, the first real Dependabot merge (including any GitHub token/repository restrictions), and review alerts, failed audits and blocked updates. The local regression tests exercise the merge decision; a live merge requires activation on main.
