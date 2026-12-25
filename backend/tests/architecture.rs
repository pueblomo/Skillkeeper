//! Architecture rules from docs/architecture/technical-architecture.md.
// shortcut: text scan, misses aliases and re-exports; use a real import graph once modules depend on each other.

use std::{error::Error, fs, path::Path};

const INFRASTRUCTURE: [&str; 4] = ["axum", "sqlx", "reqwest", "tower_http"];

/// `path` is relative to `src/`.
fn violations(path: &str, source: &str) -> Vec<String> {
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let words: Vec<&str> = code
        .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
        .collect();
    let mut found = Vec::new();

    if path.ends_with("/domain.rs") || path == "domain.rs" || path.split('/').any(|p| p == "domain")
    {
        for name in INFRASTRUCTURE {
            let used = words
                .iter()
                .any(|w| w.trim_start_matches(':').split("::").next() == Some(name));
            if used {
                found.push(format!(
                    "src/{path}: domain code must not use `{name}`. Move that code to the module's infrastructure or api layer and pass plain domain types in."
                ));
            }
        }
    }

    let own = path.split(['/', '.']).next().unwrap_or_default();
    // Whole statements, so grouped imports (`use crate::{a::repository, b}`) are covered too.
    for statement in code.split(';') {
        let compact: String = statement.split_whitespace().collect();
        for (start, _) in compact.match_indices("crate::") {
            let rest = &compact[start + "crate::".len()..];
            let entries = rest.strip_prefix('{').unwrap_or(rest);
            for entry in entries.split(',') {
                let mut segments = entry.split("::");
                let module = segments.next().unwrap_or_default();
                if module != own && segments.any(|s| s.starts_with("repository")) {
                    found.push(format!(
                        "src/{path}: must not use the repository of module `{module}`. Call a port, command or query that `{module}` exposes instead."
                    ));
                }
            }
        }
    }
    found
}

fn scan(root: &Path, dir: &Path, found: &mut Vec<String>) -> Result<usize, Box<dyn Error>> {
    let mut files = 0;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            files += scan(root, &path, found)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            let relative = path.strip_prefix(root)?.to_string_lossy();
            found.extend(violations(&relative, &fs::read_to_string(&path)?));
            files += 1;
        }
    }
    Ok(files)
}

#[test]
fn source_respects_module_boundaries() -> Result<(), Box<dyn Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    assert!(scan(&root, &root, &mut found)? > 0, "no sources scanned");
    assert!(found.is_empty(), "\n{}", found.join("\n"));
    Ok(())
}

#[test]
fn rules_detect_violations() {
    assert_eq!(
        violations("mastery/domain.rs", "use axum::Router;").len(),
        1
    );
    assert_eq!(
        violations("mastery/domain/level.rs", "fn f(p: sqlx::Pool) {}").len(),
        1
    );
    let grouped = "use crate::{\n    mastery::repository::Repo,\n};";
    assert_eq!(violations("quests/api.rs", grouped).len(), 1);
    assert_eq!(
        violations("quests/api.rs", "use crate::mastery::repository::Repo;").len(),
        1
    );
    assert!(violations("mastery/api.rs", "use crate::mastery::repository::Repo;").is_empty());
    assert!(violations("mastery/domain.rs", "// axum is not allowed here").is_empty());
}
