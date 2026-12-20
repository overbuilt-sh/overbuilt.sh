//! Keeps services domain-driven. Each service is split into bounded contexts under
//! `src/contexts/<context>/`, and each context into layers:
//!
//! - `domain`: entities, value objects, invariants. Pure Rust: no I/O crates, no
//!   generated contract types, nothing from the outer layers.
//! - `application`: use cases and the ports (traits) they need. No I/O crates or
//!   contract types either; it can't see `infrastructure` or `interface`.
//! - `infrastructure`: adapters that implement the ports (sqlx, HTTP clients).
//! - `interface`: implements the generated contract and maps to and from the domain.
//!
//! Contexts only reach each other through `application`.

use std::fs;
use std::path::{Path, PathBuf};

const LAYERS: [&str; 4] = ["domain", "application", "infrastructure", "interface"];

/// Crates a layer may not use, and the sibling layers it may not reach.
fn rules(layer: &str) -> (&'static [&'static str], &'static [&'static str]) {
    const IO: &[&str] = &[
        "sqlx",
        "axum",
        "contracts",
        "kit",
        "reqwest",
        "tokio",
        "tower",
        "tower_http",
        "hyper",
    ];
    match layer {
        "domain" => (IO, &["application", "infrastructure", "interface"]),
        "application" => (
            &["sqlx", "axum", "contracts", "reqwest", "tower", "tower_http", "hyper"],
            &["infrastructure", "interface"],
        ),
        _ => (&[], &[]),
    }
}

/// Panics with every violation in the service at `manifest_dir`. Call it from a
/// test: `kit_test::assert_architecture(env!("CARGO_MANIFEST_DIR"))`.
pub fn assert_architecture(manifest_dir: &str) {
    let contexts_dir = Path::new(manifest_dir).join("src/contexts");
    let contexts: Vec<String> = fs::read_dir(&contexts_dir)
        .unwrap_or_else(|error| panic!("{} should exist ({error})", contexts_dir.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();

    let mut violations = Vec::new();
    for context in &contexts {
        for layer in LAYERS {
            for file in rust_files(&contexts_dir.join(context).join(layer)) {
                let source = fs::read_to_string(&file).expect("read source file");
                let shown = file.strip_prefix(manifest_dir).unwrap_or(&file).display().to_string();
                check_file(&shown, &source, context, layer, &contexts, &mut violations);
            }
        }
    }
    assert!(violations.is_empty(), "architecture violations:\n  {}", violations.join("\n  "));
}

fn check_file(file: &str, source: &str, context: &str, layer: &str, contexts: &[String], violations: &mut Vec<String>) {
    let (crates, layers) = rules(layer);
    for (number, line) in code_lines(source) {
        let at = format!("{file}:{number}");
        for name in crates {
            if mentions_path(line, name) {
                violations.push(format!("{at}: `{layer}` must not use `{name}`"));
            }
        }
        for sibling in layers {
            if mentions_path(line, &format!("contexts::{context}::{sibling}")) || mentions_path(line, &format!("super::{sibling}")) {
                violations.push(format!("{at}: `{layer}` must not reach `{sibling}`"));
            }
        }
        for other in contexts.iter().filter(|other| other.as_str() != context) {
            for inner in ["domain", "infrastructure", "interface"] {
                if mentions_path(line, &format!("contexts::{other}::{inner}")) {
                    violations.push(format!("{at}: `{context}` must reach `{other}` only through its `application`"));
                }
            }
        }
    }
}

/// Line numbers and code, without comment lines or test modules' `use super::*`.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line))
        .filter(|(_, line)| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*'))
        })
}

/// True when `path` appears as a path (`sqlx::`, `use sqlx;`, `sqlx::{`), not as
/// part of a longer identifier.
fn mentions_path(line: &str, path: &str) -> bool {
    line.match_indices(path).any(|(start, _)| {
        let before = line[..start].chars().next_back();
        let after = line[start + path.len()..].chars().next();
        let starts_word = before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == ':'))
            || line[..start].ends_with("crate::")
            || line[..start].ends_with("::");
        let ends_path = matches!(after, Some(':' | ';' | ' ' | ',' | '}') | None);
        starts_word && ends_path && !line[..start].ends_with('"')
    })
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rust_files(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    // A layer can also be a single file: `domain.rs` beside the context's mod.rs.
    let single = dir.with_extension("rs");
    if single.is_file() {
        files.push(single);
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn violations(source: &str, context: &str, layer: &str) -> Vec<String> {
        let contexts = vec!["inbox".to_owned(), "handoffs".to_owned()];
        let mut found = Vec::new();
        check_file("f.rs", source, context, layer, &contexts, &mut found);
        found
    }

    #[test]
    fn domain_may_not_use_io_crates_or_outer_layers() {
        assert_eq!(violations("use sqlx::PgPool;", "inbox", "domain").len(), 1);
        assert_eq!(
            violations("use crate::contexts::inbox::application::X;", "inbox", "domain").len(),
            1
        );
        assert_eq!(violations("use super::infrastructure;", "inbox", "domain").len(), 1);
        assert!(violations("use std::fmt;\nuse serde::Serialize;", "inbox", "domain").is_empty());
    }

    #[test]
    fn identifiers_that_only_contain_a_crate_name_are_fine() {
        assert!(violations("let my_sqlx_note = 1;\nlet kitchen = 2;", "inbox", "domain").is_empty());
        assert!(violations("// uses sqlx:: elsewhere", "inbox", "domain").is_empty());
    }

    #[test]
    fn contexts_meet_only_through_application() {
        assert_eq!(
            violations("use crate::contexts::handoffs::domain::Handoff;", "inbox", "interface").len(),
            1
        );
        assert!(violations("use crate::contexts::handoffs::application::Handoffs;", "inbox", "interface").is_empty());
    }

    #[test]
    fn application_may_use_its_domain_but_not_adapters() {
        assert!(violations("use super::domain::Task;", "inbox", "application").is_empty());
        assert_eq!(violations("use axum::Json;", "inbox", "application").len(), 1);
    }
}
