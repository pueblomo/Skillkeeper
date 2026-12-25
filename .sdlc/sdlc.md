# AI SDLC notes for this repo

## All agents
- AGENTS.md has the rules; docs/architecture/ and docs/engineering/ have the design.
- Checks are the `[[check]]` list in `.sdlc/sdlc.toml`; run the same commands.
- Rust 1.100.1 comes from Homebrew, without rustup: never `cargo +1.100.1`. Run cargo in `backend/`.
- Local Node may be 26; CI and package.json require 24. Do not use APIs newer than 24.
- Checks run offline. After changing crates, run `CARGO_HOME="$PWD/target/cargo-home" cargo fetch` in `backend/`.
- Every new owner-scoped read or write needs a test where another user's ID fails.
- No DB transaction across a network call. Fake Hermes in tests.
- Layout the architecture tests rely on: Rust domain code in `domain.rs` or `domain/`, data access in a
  `repository` module; frontend layers app > pages > features > entities > shared/api.
