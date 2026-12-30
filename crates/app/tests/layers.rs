//! The layer check (MDEDIT-235): which workspace crate may depend on which.
//!
//! Cargo rejects a cycle but accepts any other new edge, so a lexer that starts depending on the
//! session, or a headless crate that starts depending on `winapi`, builds and passes. This compares
//! every direct dependency `cargo metadata` reports with the list below, exactly: one that is not
//! listed fails, and so does a listed one that is gone. A list of platform crates to look out for
//! would miss the next one.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Everything one workspace crate depends on, the workspace's own crates and everyone else's.
#[derive(Clone, Copy)]
struct Allowed {
    name: &'static str,
    normal: &'static [&'static str],
    build: &'static [&'static str],
    dev: &'static [&'static str],
}

/// A lexer: it knows offsets and the language vocabulary, and nothing else.
const fn lexer(name: &'static str) -> Allowed {
    Allowed {
        name,
        normal: &["mdedit-language", "mdedit-offsets"],
        build: &[],
        dev: &["proptest"],
    }
}

/// Bottom layer first.
const ALLOWED: &[Allowed] = &[
    Allowed {
        name: "mdedit-offsets",
        normal: &[],
        build: &[],
        dev: &[],
    },
    Allowed {
        name: "mdedit-image",
        normal: &["png", "thiserror", "zune-core", "zune-jpeg"],
        build: &[],
        dev: &["tempfile"],
    },
    Allowed {
        name: "mdedit-file",
        normal: &["encoding_rs", "thiserror"],
        build: &[],
        dev: &["proptest", "tempfile"],
    },
    Allowed {
        name: "mdedit-language",
        normal: &["mdedit-offsets"],
        build: &[],
        dev: &[],
    },
    Allowed {
        name: "mdedit-text",
        normal: &["mdedit-offsets", "thiserror"],
        build: &[],
        dev: &[],
    },
    lexer("mdedit-json"),
    lexer("mdedit-yaml"),
    lexer("mdedit-xml"),
    lexer("mdedit-toml"),
    lexer("mdedit-ini"),
    Allowed {
        name: "mdedit-highlight",
        normal: &["mdedit-language", "mdedit-offsets", "syntect"],
        build: &["syntect"],
        dev: &["proptest"],
    },
    Allowed {
        name: "mdedit-markers",
        normal: &["mdedit-language", "mdedit-offsets", "pulldown-cmark"],
        build: &[],
        dev: &["criterion", "proptest", "pulldown-cmark", "serde_json"],
    },
    Allowed {
        name: "mdedit-document",
        normal: &[
            "mdedit-language",
            "mdedit-markers",
            "mdedit-offsets",
            "ropey",
            "thiserror",
            "unicode-segmentation",
        ],
        build: &[],
        dev: &[
            "criterion",
            "mdedit-ini",
            "mdedit-json",
            "mdedit-toml",
            "mdedit-yaml",
            "proptest",
        ],
    },
    Allowed {
        name: "mdedit-session",
        normal: &[
            "mdedit-document",
            "mdedit-file",
            "mdedit-language",
            "mdedit-offsets",
            "serde",
            "serde_json",
            "thiserror",
        ],
        build: &[],
        dev: &["proptest", "tempfile"],
    },
    Allowed {
        name: "mdedit-text-dwrite",
        normal: &["mdedit-offsets", "mdedit-text", "windows", "windows-core"],
        build: &[],
        dev: &[],
    },
    Allowed {
        name: "mdedit-menu-win",
        normal: &["muda", "windows-sys"],
        build: &[],
        dev: &[],
    },
    Allowed {
        name: "mdedit-shell-win",
        normal: &["thiserror", "windows", "windows-core"],
        build: &[],
        dev: &["windows"],
    },
    Allowed {
        name: "mdedit-app",
        normal: &[
            "arboard",
            "bytemuck",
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
            "pollster",
            "rfd",
            "serde",
            "serde_json",
            "thiserror",
            "wgpu",
            "winit",
        ],
        build: &["embed-manifest", "embed-resource"],
        dev: &["cucumber", "png", "tempfile"],
    },
];

/// Every difference between the graph in `cargo metadata`'s output and `allowed`, one line each,
/// naming both ends. A target-specific dependency counts like any other.
fn violations(metadata: &Value, allowed: &[Allowed]) -> Vec<String> {
    let mut actual: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for package in metadata["packages"].as_array().unwrap() {
        let edges = actual.entry(package["name"].as_str().unwrap()).or_default();
        for dependency in package["dependencies"].as_array().unwrap() {
            let name = dependency["name"].as_str().unwrap();
            edges.insert((dependency["kind"].as_str().unwrap_or("normal"), name));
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
    Allowed {
        name: "mdedit-low",
        normal: &["serde"],
        build: &[],
        dev: &[],
    },
    Allowed {
        name: "mdedit-high",
        normal: &["mdedit-low"],
        build: &[],
        dev: &[],
    },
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
        ("mdedit-low", &[(None, "serde"), (None, "mdedit-high")]),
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
        ("mdedit-low", &[(None, "serde")]),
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

/// Including ones nobody would have thought to list as platform crates.
#[test]
fn an_external_crate_nobody_listed_is_a_violation() {
    for external in ["winapi", "winreg", "raw-window-handle", "windows"] {
        let metadata = graph(&[
            ("mdedit-low", &[(None, "serde"), (None, external)]),
            ("mdedit-high", &[(None, "mdedit-low")]),
        ]);

        assert_eq!(
            violations(&metadata, FIXTURE),
            [format!("mdedit-low -> {external} (normal) is not allowed")]
        );
    }
}

#[test]
fn a_listed_edge_that_is_gone_is_a_violation() {
    let metadata = graph(&[("mdedit-low", &[(None, "serde")]), ("mdedit-high", &[])]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        ["mdedit-high -> mdedit-low (normal) is allowed but no longer there"]
    );
}

#[test]
fn a_crate_missing_from_either_side_is_a_violation() {
    let metadata = graph(&[
        ("mdedit-low", &[(None, "serde")]),
        ("mdedit-new", &[(None, "mdedit-low")]),
    ]);

    assert_eq!(
        violations(&metadata, FIXTURE),
        [
            "mdedit-new is not in the allow-list; it depends on {(\"normal\", \"mdedit-low\")}",
            "mdedit-high is in the allow-list but not in the workspace",
        ]
    );
}
