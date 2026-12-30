//! The layer check (MDEDIT-235): which workspace crate may depend on which.
//!
//! Cargo rejects a cycle but accepts any other new edge, so a lexer that starts depending on the
//! session, or a headless crate that starts depending on `windows`, builds and passes. This compares
//! what `cargo metadata` says against the list below, exactly: an edge that is not listed fails, and
//! so does a listed one that is gone.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The windowing, GPU and platform crates. Watched alongside the workspace's own.
const PLATFORM: &[&str] = &[
    "arboard",
    "muda",
    "rfd",
    "wgpu",
    "windows",
    "windows-core",
    "windows-sys",
    "winit",
];

/// What one workspace crate may depend on. A crate with an empty list is a leaf.
#[derive(Clone, Copy)]
struct Allowed {
    name: &'static str,
    normal: &'static [&'static str],
    build: &'static [&'static str],
    dev: &'static [&'static str],
}

const fn normal(name: &'static str, normal: &'static [&'static str]) -> Allowed {
    Allowed {
        name,
        normal,
        build: &[],
        dev: &[],
    }
}

/// A lexer or highlighter: it knows offsets and the language vocabulary, and nothing else.
const LANGUAGE: &[&str] = &["mdedit-language", "mdedit-offsets"];

/// Bottom layer first.
const ALLOWED: &[Allowed] = &[
    normal("mdedit-offsets", &[]),
    normal("mdedit-image", &[]),
    normal("mdedit-file", &[]),
    normal("mdedit-language", &["mdedit-offsets"]),
    normal("mdedit-text", &["mdedit-offsets"]),
    normal("mdedit-json", LANGUAGE),
    normal("mdedit-yaml", LANGUAGE),
    normal("mdedit-xml", LANGUAGE),
    normal("mdedit-toml", LANGUAGE),
    normal("mdedit-ini", LANGUAGE),
    normal("mdedit-highlight", LANGUAGE),
    normal("mdedit-markers", LANGUAGE),
    Allowed {
        name: "mdedit-document",
        normal: &["mdedit-language", "mdedit-markers", "mdedit-offsets"],
        build: &[],
        dev: &["mdedit-ini", "mdedit-json", "mdedit-toml", "mdedit-yaml"],
    },
    normal(
        "mdedit-session",
        &[
            "mdedit-document",
            "mdedit-file",
            "mdedit-language",
            "mdedit-offsets",
        ],
    ),
    normal(
        "mdedit-text-dwrite",
        &["mdedit-offsets", "mdedit-text", "windows", "windows-core"],
    ),
    normal("mdedit-menu-win", &["muda", "windows-sys"]),
    Allowed {
        name: "mdedit-shell-win",
        normal: &["windows", "windows-core"],
        build: &[],
        dev: &["windows"],
    },
    normal(
        "mdedit-app",
        &[
            "arboard",
            "mdedit-document",
            "mdedit-file",
            "mdedit-highlight",
            "mdedit-image",
            "mdedit-ini",
            "mdedit-json",
            "mdedit-language",
            "mdedit-markers",
            "mdedit-menu-win",
            "mdedit-offsets",
            "mdedit-session",
            "mdedit-shell-win",
            "mdedit-text",
            "mdedit-text-dwrite",
            "mdedit-toml",
            "mdedit-xml",
            "mdedit-yaml",
            "rfd",
            "wgpu",
            "winit",
        ],
    ),
];

/// Every difference between the graph in `cargo metadata`'s output and `allowed`, one line each,
/// naming both ends. A target-specific dependency counts like any other.
fn violations(metadata: &Value, allowed: &[Allowed]) -> Vec<String> {
    let mut actual: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for package in metadata["packages"].as_array().unwrap() {
        let edges = actual.entry(package["name"].as_str().unwrap()).or_default();
        for dependency in package["dependencies"].as_array().unwrap() {
            let name = dependency["name"].as_str().unwrap();
            if name.starts_with("mdedit-") || PLATFORM.contains(&name) {
                edges.insert((dependency["kind"].as_str().unwrap_or("normal"), name));
            }
        }
    }

    let mut found = Vec::new();
    for (name, edges) in &actual {
        let Some(entry) = allowed.iter().find(|entry| entry.name == *name) else {
            found.push(format!(
                "{name} is not in the allow-list; it depends on {edges:?}"
            ));
            continue;
        };
        let listed: BTreeSet<(&str, &str)> = [
            ("normal", entry.normal),
            ("build", entry.build),
            ("dev", entry.dev),
        ]
        .into_iter()
        .flat_map(|(kind, names)| names.iter().map(move |to| (kind, *to)))
        .collect();
        for (kind, to) in edges.difference(&listed) {
            found.push(format!("{name} -> {to} ({kind}) is not allowed"));
        }
        for (kind, to) in listed.difference(edges) {
            found.push(format!(
                "{name} -> {to} ({kind}) is allowed but no longer there"
            ));
        }
    }
    for entry in allowed {
        if !actual.contains_key(entry.name) {
            found.push(format!(
                "{} is in the allow-list but not in the workspace",
                entry.name
            ));
        }
    }
    found
}

#[test]
fn the_workspace_keeps_its_layers() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(manifest)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let found = violations(&serde_json::from_slice(&output.stdout).unwrap(), ALLOWED);
    assert!(
        found.is_empty(),
        "the dependency graph differs from the allow-list in tests/layers.rs:\n  {}\n\
         A new edge needs a reason in the PR: add it to the list and say why there. \
         A removed one comes off the list.",
        found.join("\n  ")
    );
}

/// A dependency as `(kind, name)`; `cargo metadata` gives a normal one no kind.
type Edge<'a> = (Option<&'a str>, &'a str);

/// `cargo metadata`'s shape, cut down to what is read.
fn graph(packages: &[(&str, &[Edge<'_>])]) -> Value {
    let packages: Vec<Value> = packages
        .iter()
        .map(|(name, edges)| {
            let edges: Vec<Value> = edges
                .iter()
                .map(|(kind, to)| json!({ "name": to, "kind": kind }))
                .collect();
            json!({ "name": name, "dependencies": edges })
        })
        .collect();
    json!({ "packages": packages })
}

const FIXTURE: &[Allowed] = &[
    normal("mdedit-low", &[]),
    normal("mdedit-high", &["mdedit-low"]),
];

#[test]
fn a_graph_that_matches_its_list_has_no_violations() {
    let metadata = graph(&[
        ("mdedit-low", &[(None, "serde")]),
        ("mdedit-high", &[(None, "mdedit-low")]),
    ]);

    assert_eq!(violations(&metadata, FIXTURE), Vec::<String>::new());
}

#[test]
fn an_edge_across_the_layers_is_a_violation() {
    let metadata = graph(&[
        ("mdedit-low", &[(None, "mdedit-high")]),
        ("mdedit-high", &[(None, "mdedit-low")]),
    ]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        ["mdedit-low -> mdedit-high (normal) is not allowed"]
    );
}

#[test]
fn an_allowed_edge_does_not_allow_the_same_edge_for_tests_or_builds() {
    let metadata = graph(&[
        ("mdedit-low", &[]),
        (
            "mdedit-high",
            &[
                (None, "mdedit-low"),
                (Some("dev"), "mdedit-low"),
                (Some("build"), "mdedit-low"),
            ],
        ),
    ]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        [
            "mdedit-high -> mdedit-low (build) is not allowed",
            "mdedit-high -> mdedit-low (dev) is not allowed",
        ]
    );
}

#[test]
fn a_platform_crate_in_a_headless_crate_is_a_violation() {
    for platform in PLATFORM {
        let metadata = graph(&[
            ("mdedit-low", &[(None, platform)]),
            ("mdedit-high", &[(None, "mdedit-low")]),
        ]);

        assert_eq!(
            violations(&metadata, FIXTURE),
            [format!("mdedit-low -> {platform} (normal) is not allowed")]
        );
    }
}

#[test]
fn a_listed_edge_that_is_gone_is_a_violation() {
    let metadata = graph(&[("mdedit-low", &[]), ("mdedit-high", &[])]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        ["mdedit-high -> mdedit-low (normal) is allowed but no longer there"]
    );
}

#[test]
fn a_crate_missing_from_either_side_is_a_violation() {
    let metadata = graph(&[("mdedit-low", &[]), ("mdedit-new", &[(None, "mdedit-low")])]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        [
            "mdedit-new is not in the allow-list; it depends on {(\"normal\", \"mdedit-low\")}",
            "mdedit-high is in the allow-list but not in the workspace",
        ]
    );
}
