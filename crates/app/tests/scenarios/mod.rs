//! Whole workflows, written as Gherkin in `tests/features/` and run by cucumber (MDEDIT-235).
//!
//! One `#[test]` per feature file, so nextest gives each its own process and a failure names the
//! file. They live in the one integration binary like everything else here (MDEDIT-182).
//!
//! `cargo nextest run -p mdedit-app -E 'test(/^scenarios::editing/)'` runs one of them.

mod steps;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use cucumber::World as _;
use cucumber::event::ScenarioFinished;
use cucumber::gherkin;
use cucumber::writer::Stats as _;
use mdedit_app::clipboard::Clipboard;
use mdedit_app::editor::Editor;
use mdedit_app::prompt::{Conflict, ConflictPrompt, Conflicting};
use tempfile::TempDir;

use crate::stub::Grid;

/// One scenario's state: a directory of files, and the editor if one is running.
#[derive(cucumber::World)]
#[world(init = Self::new)]
pub struct Scenario {
    dir: TempDir,
    editor: Option<Editor<Grid>>,
    /// Each file's bytes as last written by the scenario itself, never by the editor.
    given: BTreeMap<String, Vec<u8>>,
    /// The encoding each file was written in, as `mdedit_file::choices` labels it.
    encodings: BTreeMap<String, String>,
    answers: Answers,
    clipboard: Shared,
    messages: Rc<RefCell<Vec<String>>>,
    /// What the session file said about the previous run, as the last start read it.
    ended_cleanly: Cell<Option<bool>>,
}

impl std::fmt::Debug for Scenario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Scenario")
            .field("dir", &self.dir.path())
            .finish_non_exhaustive()
    }
}

impl Scenario {
    fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
            editor: None,
            given: BTreeMap::new(),
            encodings: BTreeMap::new(),
            answers: Answers::default(),
            clipboard: Shared::default(),
            messages: Rc::default(),
            ended_cleanly: Cell::new(None),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn session(&self) -> PathBuf {
        self.path("session.json")
    }
}

/// Answers conflicts from a script. A question nobody scripted an answer to fails the scenario.
#[derive(Debug, Clone, Default)]
struct Answers {
    scripted: Rc<RefCell<VecDeque<Conflict>>>,
    asked: Rc<RefCell<Vec<Conflicting>>>,
}

impl ConflictPrompt for Answers {
    fn ask(&mut self, name: &str, why: Conflicting) -> Conflict {
        self.asked.borrow_mut().push(why);
        self.scripted
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| panic!("asked about {name} with no answer scripted"))
    }
}

#[derive(Debug, Clone, Default)]
struct Shared(Rc<RefCell<Option<String>>>);

impl Clipboard for Shared {
    fn read(&mut self) -> Option<String> {
        self.0.borrow().clone()
    }

    fn write(&mut self, text: &str) {
        *self.0.borrow_mut() = Some(text.to_owned());
    }
}

/// A scripted answer nobody asked for means the question the scenario is about never came up.
fn every_answer_was_used<'a>(
    _: &'a gherkin::Feature,
    _: Option<&'a gherkin::Rule>,
    _: &'a gherkin::Scenario,
    _: &'a ScenarioFinished,
    world: Option<&'a mut Scenario>,
) -> Pin<Box<dyn Future<Output = ()> + 'a>> {
    Box::pin(async move {
        if let Some(world) = world {
            let unused = world.answers.scripted.borrow();
            assert!(unused.is_empty(), "scripted but never asked: {unused:?}");
        }
    })
}

/// The outlines in a file that would run nothing. Cucumber expands each into one scenario per row,
/// so one with no rows disappears without a word, however many other scenarios the file has.
fn empty_outlines(feature: &Path) -> Vec<String> {
    // A file that does not parse is counted by the run itself.
    let Ok(parsed) = gherkin::Feature::parse_path(feature, gherkin::GherkinEnv::default()) else {
        return Vec::new();
    };
    parsed
        .scenarios
        .iter()
        .chain(parsed.rules.iter().flat_map(|rule| &rule.scenarios))
        .filter(|scenario| {
            let outline = ["Scenario Outline", "Scenario Template"]
                .contains(&scenario.keyword.as_str())
                || !scenario.examples.is_empty();
            // The first row of a table is its header.
            let empty = |examples: &gherkin::Examples| {
                examples
                    .table
                    .as_ref()
                    .is_none_or(|table| table.rows.len() < 2)
            };
            outline && (scenario.examples.is_empty() || scenario.examples.iter().any(empty))
        })
        .map(|scenario| format!("no examples for the outline {:?}", scenario.name))
        .collect()
}

/// Runs every scenario in one file, and says what was wrong if any did not run to a pass.
///
/// Cucumber on its own reports a step with no definition as skipped and succeeds, and succeeds on a
/// file with nothing in it. Both are failures here.
fn check(feature: &Path) -> Result<(), String> {
    let scenarios = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&scenarios);
    let writer = pollster::block_on(
        Scenario::cucumber()
            // Without this cucumber reads the process's arguments, which are nextest's.
            .with_default_cli()
            .max_concurrent_scenarios(1)
            .after(every_answer_was_used)
            .filter_run(feature.to_path_buf(), move |_, _, _| {
                counted.fetch_add(1, Ordering::Relaxed);
                true
            }),
    );
    let counts = [
        ("files that did not parse", writer.parsing_errors()),
        ("failed steps", writer.failed_steps()),
        ("undefined or skipped steps", writer.skipped_steps()),
        ("failed hooks", writer.hook_errors()),
    ];
    let mut wrong: Vec<String> = counts
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(what, count)| format!("{count} {what}"))
        .collect();
    wrong.extend(empty_outlines(feature));
    if scenarios.load(Ordering::Relaxed) == 0 {
        wrong.push("no scenarios".to_owned());
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join(", "))
    }
}

fn features() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("features")
}

macro_rules! feature_tests {
    ($($test:ident => $file:literal,)*) => {
        const RUN: &[&str] = &[$($file),*];

        $(
            #[test]
            fn $test() {
                if let Err(wrong) = check(&features().join($file)) {
                    panic!("{}: {wrong}", $file);
                }
            }
        )*
    };
}

feature_tests! {
    editing => "editing.feature",
    encodings_and_line_endings => "encodings.feature",
    external_changes => "external.feature",
    find_and_replace => "find_replace.feature",
    preview_and_tables => "preview.feature",
    recovery_after_a_crash => "recovery.feature",
}

/// A feature file with no `#[test]` is never run, and passes by not existing.
#[test]
fn every_feature_file_is_run_by_a_test() {
    let mut found: Vec<String> = std::fs::read_dir(features())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    let mut run = RUN.to_vec();
    run.sort_unstable();
    assert_eq!(found, run, "tests/features against feature_tests!");
}

/// What `check` says about a feature file holding `text`.
fn checked(text: &str) -> Result<(), String> {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("proof.feature");
    std::fs::write(&path, text).unwrap();
    check(&path)
}

const PASSING: &str = "Feature: f\n  Scenario: s\n    Given a file \"a.md\" containing:\n      \"\"\"\n      a\n      \"\"\"\n";

#[test]
fn a_scenario_that_passes_is_accepted() {
    assert_eq!(checked(PASSING), Ok(()));
}

#[test]
fn a_step_that_fails_fails_the_run() {
    let text = format!(
        "{PASSING}    Then the file \"a.md\" now holds:\n      \"\"\"\n      b\n      \"\"\"\n"
    );
    assert_eq!(checked(&text), Err("1 failed steps".to_owned()));
}

#[test]
fn a_step_nobody_defined_fails_the_run() {
    let text = format!("{PASSING}    When I do something nobody wrote a step for\n");
    assert_eq!(
        checked(&text),
        Err("1 undefined or skipped steps".to_owned())
    );
}

#[test]
fn a_file_that_does_not_parse_fails_the_run() {
    let wrong = checked("this is not a feature file\n");
    assert!(
        wrong
            .as_ref()
            .is_err_and(|why| why.contains("did not parse")),
        "{wrong:?}"
    );
}

#[test]
fn a_feature_with_no_scenarios_fails_the_run() {
    assert_eq!(checked("Feature: f\n"), Err("no scenarios".to_owned()));
}

#[test]
fn a_scripted_answer_nobody_asked_for_fails_the_run() {
    let text =
        format!("{PASSING}    Given I will answer \"reload\" when asked about a changed file\n");
    assert_eq!(checked(&text), Err("1 failed hooks".to_owned()));
}

#[test]
fn an_outline_with_no_examples_fails_the_run_beside_a_scenario_that_passes() {
    let outline = "  Scenario Outline: o\n    Given a file \"b.md\" containing:\n      \"\"\"\n      a\n      \"\"\"\n";
    for examples in ["", "    Examples:\n", "    Examples:\n      | name |\n"] {
        assert_eq!(
            checked(&format!("{PASSING}{outline}{examples}")),
            Err("no examples for the outline \"o\"".to_owned()),
            "{examples:?}"
        );
    }
    assert_eq!(
        checked(&format!(
            "{PASSING}{outline}    Examples:\n      | name |\n      | b |\n"
        )),
        Ok(())
    );
}
