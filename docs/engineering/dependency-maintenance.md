# Automated dependency maintenance

Skillkeeper uses GitHub-hosted Dependabot and GitHub Actions, with no updater services or credentials required on the self-hosted application. The repository owner retains merge and deployment authority.

## Automatic version updates

[Dependabot configuration](../../.github/dependabot.yml) checks the following every Monday, starting at 06:00 Europe/Berlin, and raises pull requests against the default branch:

| Ecosystem | Directory | Update approach |
| --- | --- | --- |
| Cargo | `/backend` | Direct/transitive dependencies, grouped patch releases; other versions individually |
| npm | `/frontend` | React and Vite/Vitest compatible updates grouped; other patches grouped, major versions reviewed individually |
| Docker | `/` | Base/build image tags; Node remains on major 24; Rust builder upgrade coordinated with the compiler pin |
| GitHub Actions | `/` | Action references including pinned commit SHAs; grouped patches, separate major/minor updates |

Routine releases wait seven days before consideration to reduce immediate exposure to newly published packages. That cooldown does not apply to Dependabot security updates. Security fixes may involve transitive dependencies or breaking changes and are reviewed promptly rather than blindly grouped or skipped. Enable Dependabot alerts and security updates in repository Settings → Advanced Security (or Security and quality); those repository settings are distinct from the version-update configuration. Security update availability depends on the ecosystem and GitHub advisory coverage.

Rust compiler upgrades are deliberately coordinated across `rust-toolchain.toml`, `Dockerfile`, commands in both CI workflows and relevant documentation. Node major upgrades also require coordinated compatibility review. Do not suppress a compiler/base-image security issue: open a dedicated remediation PR when notified. The existing pinned image tags are pulled freshly at build time.

## Daily vulnerability audit

The [Dependency Audit workflow](../../.github/workflows/dependency-audit.yml) runs daily at 03:17 UTC, can be dispatched manually, and executes when its configuration is modified in a pull request. It independently audits the checked-in Cargo lockfile (RustSec), the complete npm lockfile (including development dependencies), and an image rebuilt with `docker build --pull` (Grype). The same blocking thresholds and non-root/size checks used by the mandatory Quality Gate apply here; scanner or input failures fail the job. The audit never rewrites lockfiles, publishes images, accesses a deployed host, adds scanner exceptions, or merges PRs. A successful rebuilt-image scan is not a scan of a previously deployed image.

## Review and merge process

- Dependabot creates update PRs with the actual manifest and lockfile diffs; the existing full [Quality Gates](quality-gates.md) workflow runs on every PR, including Dependabot PRs.
- The protected branch requires successful `Quality Gate`; no direct dependency pushes or bypass. Review version changes, release notes, lockfile diffs, new transitive dependencies and security findings. Major updates and compiler changes require explicit compatibility review.
- When a dependency update breaks a gate, fix compatibility on a reviewed branch or defer the non-security update with a documented reason. Urgent security blockers must be tracked and remediated, not waived to obtain a green check.
- The owner reviews and merges successful PRs. Auto-merge is not enabled by this configuration; adopting it would require a separately approved policy and restricted identity. A green check is not sufficient to establish supply-chain trust by itself.
- Deployment remains a separate release concern. These workflows do not restart or automatically upgrade a running Mac mini installation. Versioned image publication and safe deployment/rollback with persistent SQLite data are addressed by later release work.

GitHub's Dependabot status is available under Insights → Dependency graph → Dependabot, and audit results under Actions. A schedule begins once the configuration is merged into the default branch. The owner should verify the first scheduled runs and review alerts/failed audits.
