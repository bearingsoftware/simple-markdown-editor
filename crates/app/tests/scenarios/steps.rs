//! The steps. Each one is something a person does to the editor, or something they can see
//! afterwards: in the file's bytes, on the screen, or in what they are asked.

#![allow(
    clippy::needless_pass_by_value,
    reason = "cucumber parses each argument into an owned value"
)]

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use mdedit_app::SAMPLE;
use mdedit_app::clipboard::Clipboard as _;
use mdedit_app::editor::Editor;
use mdedit_app::field::Press;
use mdedit_app::find::Key;
use mdedit_app::prompt::{Closing, Conflict, Conflicting, Unsaved, UnsavedPrompt};
use mdedit_app::view::Mode;
use mdedit_document::Selection;
use mdedit_menu_win::Command;
use mdedit_offsets::ByteOffset;
use mdedit_session::Workspace;
use mdedit_session::snapshot::Store;

use super::Scenario;
use crate::stub::{ADVANCE, Grid};

const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 600.0;

impl Scenario {
    fn editor(&mut self) -> &mut Editor<Grid> {
        self.editor.as_mut().expect("no editor is running")
    }

    /// Draws, as the window would after anything a person did.
    fn draw(&mut self) {
        let _ = self.editor().build_frame(WIDTH, HEIGHT, 1.0);
    }

    /// Wires a new editor up as `main` does, minus the window.
    fn start(&mut self, mut editor: Editor<Grid>) {
        editor.with_conflict_prompt(Box::new(self.answers.clone()));
        editor.with_clipboard(Box::new(self.clipboard.clone()));
        let messages = self.messages.clone();
        editor.with_messages(Box::new(move |message| {
            messages.borrow_mut().push(message.to_owned());
        }));
        editor.with_session_path(self.session());
        editor.with_snapshot_store(Store::in_directory(self.path("recovery")));
        self.editor = Some(editor);
    }

    /// Starts the editor as `main` does, in its order: the files named, or else the session's tabs,
    /// or else the sample; then the stored work on top; then the session written.
    fn launch(&mut self, arguments: &[PathBuf]) {
        let session = self.session();
        let editor = if arguments.is_empty() {
            match Workspace::restore_session(&session) {
                Ok((workspace, _)) if !workspace.tabs().is_empty() => {
                    let mut editor = Editor::with_workspace(workspace, Grid::lettered());
                    editor.activate_saved_tab();
                    editor
                }
                _ => Editor::new(SAMPLE, Grid::lettered()),
            }
        } else {
            let mut workspace = Workspace::new();
            for path in arguments {
                workspace.add(path.clone());
            }
            let mut editor = Editor::with_workspace(workspace, Grid::lettered());
            editor.activate_saved_tab();
            editor
        };
        self.start(editor);
        let ended_cleanly = mdedit_session::last_run_ended_cleanly(&session);
        self.ended_cleanly.set(Some(ended_cleanly));
        self.editor().restore_unsaved_work(ended_cleanly);
        if !self.editor().workspace().tabs().is_empty() {
            self.editor().save_session(&session);
        }
        self.draw();
    }

    /// A file that was there before the scenario began. Dated long ago, so that any later write of
    /// it shows.
    fn put(&mut self, name: &str, encoding: &str, text: &str) {
        self.write(name, encoding, text);
        std::fs::File::options()
            .write(true)
            .open(self.path(name))
            .unwrap()
            .set_modified(long_ago())
            .unwrap();
    }

    fn write(&mut self, name: &str, encoding: &str, text: &str) {
        let bytes = encode(encoding, text, true);
        std::fs::write(self.path(name), &bytes).unwrap();
        self.given.insert(name.to_owned(), bytes);
        self.encodings.insert(name.to_owned(), encoding.to_owned());
    }

    fn on_disk(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.path(name)).unwrap()
    }

    /// Puts the caret at the end of a line, by way of Go to Line and End.
    fn go_to_end_of(&mut self, line: usize) {
        let editor = self.editor();
        editor.apply_chord("g", false);
        editor.apply_find_key(&Key::Edit(Press::Text(line.to_string())), false);
        editor.apply_find_key(&Key::Next, false);
        self.draw();
        self.editor().press_end(false);
    }

    fn search(&mut self, chord: &str, needle: &str) {
        let editor = self.editor();
        editor.apply_chord(chord, false);
        editor.apply_find_key(&Key::Edit(Press::Text(needle.to_owned())), false);
    }

    fn replacing(&mut self, needle: &str, with: &str) {
        self.search("h", needle);
        let editor = self.editor();
        editor.apply_find_key(&Key::NextField, false);
        editor.apply_find_key(&Key::Edit(Press::Text(with.to_owned())), false);
        self.draw();
    }
}

fn long_ago() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000)
}

/// The bytes `text` is in an encoding, written here rather than asked of the editor.
fn encode(encoding: &str, text: &str, bom: bool) -> Vec<u8> {
    let mark = |bytes: &[u8]| if bom { bytes.to_vec() } else { Vec::new() };
    match encoding {
        "UTF-8" => text.as_bytes().to_vec(),
        "UTF-8 with BOM" => [mark(&[0xEF, 0xBB, 0xBF]), text.as_bytes().to_vec()].concat(),
        "UTF-16 LE" => [
            mark(&[0xFF, 0xFE]),
            text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        ]
        .concat(),
        "windows-1252" => text
            .chars()
            .map(|c| u8::try_from(c).expect("only Latin-1 in these scenarios"))
            .collect(),
        other => panic!("no encoder for {other}"),
    }
}

/// A docstring as the file's text: its lines, each ended by `ending`. `␣` stands for a space at the
/// end of a line, which an editor would strip from the feature file.
fn lines(step: &Step, ending: &str) -> String {
    let text = step
        .docstring
        .as_deref()
        .expect("the step needs a docstring");
    text.trim_matches(['\r', '\n'])
        .lines()
        .map(|line| line.replace('␣', " ") + ending)
        .collect::<Vec<_>>()
        .concat()
}

fn ending(name: &str) -> &'static str {
    match name {
        "Windows" => "\r\n",
        "Unix" => "\n",
        "old Mac" => "\r",
        other => panic!("unknown kind of line break: {other}"),
    }
}

// ---- files ----

#[given(expr = "a file {string} containing:")]
fn a_file(world: &mut Scenario, name: String, step: &Step) {
    world.put(&name, "UTF-8", &lines(step, "\n"));
}

#[given(expr = "a file {string} with no final line break, containing:")]
fn an_unterminated_file(world: &mut Scenario, name: String, step: &Step) {
    let text = lines(step, "\n");
    world.put(&name, "UTF-8", text.strip_suffix('\n').unwrap());
}

#[given(expr = "a file {string} with Windows line breaks, containing:")]
fn a_windows_file(world: &mut Scenario, name: String, step: &Step) {
    world.put(&name, "UTF-8", &lines(step, "\r\n"));
}

#[given(expr = "a file {string} with old Mac line breaks, containing:")]
fn an_old_mac_file(world: &mut Scenario, name: String, step: &Step) {
    world.put(&name, "UTF-8", &lines(step, "\r"));
}

#[given(expr = "a file {string} saved as {string}, containing:")]
fn an_encoded_file(world: &mut Scenario, name: String, encoding: String, step: &Step) {
    world.put(&name, &encoding, &lines(step, "\n"));
}

#[given(expr = "a file {string} with these lines:")]
fn a_mixed_file(world: &mut Scenario, name: String, step: &Step) {
    let table = step.table.as_ref().expect("the step needs a table");
    let text = table
        .rows
        .iter()
        .map(|row| row[0].clone() + ending(&row[1]))
        .collect::<Vec<_>>()
        .concat();
    world.put(&name, "UTF-8", &text);
}

#[when(expr = "another program rewrites {string} as:")]
fn another_program_writes(world: &mut Scenario, name: String, step: &Step) {
    // The editor tells a change by modification time and length, and timestamps are coarse.
    std::thread::sleep(Duration::from_millis(20));
    world.write(&name, "UTF-8", &lines(step, "\n"));
}

// ---- the editor's life ----

/// The first of these in a scenario is a launch naming the file, as from Explorer. A later one is
/// the Open dialog in the running editor, which does not write the session.
#[given(expr = "I have launched the editor with {string}")]
#[given(expr = "I have opened {string}")]
#[when(expr = "I open {string}")]
fn open(world: &mut Scenario, name: String) {
    let path = world.path(&name);
    if world.editor.is_none() {
        let path = mdedit_session::path::from_command_line(&path).unwrap();
        world.launch(&[path]);
    } else {
        // It answers false for a file that is not UTF-8, which still gets its tab.
        world.editor().open_paths(&[path]);
        world.draw();
    }
    let showing = world.editor().workspace().active_path();
    assert_eq!(
        showing.and_then(|path| path.file_name()),
        Some(name.as_ref()),
        "{name} has no tab"
    );
}

#[when(expr = "I switch to the tab for {string}")]
fn switch_tab(world: &mut Scenario, name: String) {
    let index = world
        .editor()
        .workspace()
        .tabs()
        .iter()
        .position(|tab| tab.path().and_then(|path| path.file_name()) == Some(name.as_ref()))
        .unwrap_or_else(|| panic!("no tab for {name}"));
    assert!(world.editor().show_tab(index), "could not show {name}");
    world.draw();
}

/// The idle tick, which stores unsaved work and drops the copy of work since saved.
#[when("I pause long enough for the editor to store my work")]
fn pause(world: &mut Scenario) {
    world.editor().on_idle();
}

/// What the loop does: asks when to wake after the last thing done, and fires only that.
#[when("I leave the editor alone")]
fn leave_alone(world: &mut Scenario) {
    if let Some(at) = world.editor().wake_after_event() {
        world.editor().fire_due(at);
    }
}

#[when(expr = "I paste {string} from the menu at the end of line {int}")]
fn paste_from_menu(world: &mut Scenario, text: String, line: usize) {
    world.go_to_end_of(line);
    world.clipboard.write(&text);
    assert!(world.editor().apply_command(Command::Paste));
    world.draw();
}

#[when("I save from the menu")]
fn save_from_menu(world: &mut Scenario) {
    world.editor().apply_command(Command::Save);
    world.draw();
}

#[when("the editor is killed")]
fn killed(world: &mut Scenario) {
    world.editor = None;
}

#[when("I quit the editor")]
fn quit(world: &mut Scenario) {
    let session = world.session();
    assert!(world.editor().may_close());
    if !world.editor().workspace().tabs().is_empty() {
        world.editor().save_session_on_exit(&session);
    }
    world.editor = None;
}

#[when("I start the editor again")]
fn start_again(world: &mut Scenario) {
    world.launch(&[]);
}

#[when(expr = "I start the editor again with {string} and {string}")]
fn start_again_naming(world: &mut Scenario, first: String, second: String) {
    let named = [world.path(&first), world.path(&second)];
    world.launch(&named);
}

/// Stands a directory where the second tab's next copy is written from.
#[when("the store fails after its next write")]
fn store_fails(world: &mut Scenario) {
    let next = world.editor().workspace().tabs()[1].snapshot_id();
    let block = world.path("recovery").join(format!("{next}.tmp"));
    std::fs::create_dir(block).unwrap();
}

#[when(expr = "I start a new document reading {string}")]
fn new_document(world: &mut Scenario, text: String) {
    assert!(world.editor().apply_command(Command::New));
    world.editor().insert_text(&text);
    world.draw();
}

#[when("I close the tab and discard its work")]
fn close_and_discard(world: &mut Scenario) {
    world.editor().with_prompt(Box::new(Discards));
    assert!(world.editor().apply_command(Command::Close));
    world.draw();
}

#[derive(Debug)]
struct Discards;

impl UnsavedPrompt for Discards {
    fn ask(&mut self, _: &str, _: Closing) -> Unsaved {
        Unsaved::Discard
    }
}

#[then(expr = "no tab contains {string}")]
fn no_tab_contains(world: &mut Scenario, text: String) {
    let held = world.editor().workspace().tabs().iter().any(|tab| {
        tab.open()
            .is_some_and(|open| open.document.to_string().contains(&text))
    });
    assert!(!held, "a tab still holds {text:?}");
}

#[when("I return to the editor")]
fn return_to_the_editor(world: &mut Scenario) {
    world.editor().check_disk();
    world.draw();
}

// ---- typing and commands ----

#[when(expr = "I type {string} at the end of line {int}")]
fn type_at_end(world: &mut Scenario, text: String, line: usize) {
    world.go_to_end_of(line);
    world.editor().insert_text(&text);
    world.draw();
}

#[when(expr = "I add a line reading {string} after line {int}")]
fn add_a_line(world: &mut Scenario, text: String, line: usize) {
    world.go_to_end_of(line);
    world.editor().insert_newline();
    world.editor().insert_text(&text);
    world.draw();
}

#[when(expr = "I insert a table row below line {int}")]
fn insert_a_row(world: &mut Scenario, line: usize) {
    let document = world.editor().document_mut();
    // Inside the first cell, past the pipe and the space.
    let at = ByteOffset::new(document.rope().line_to_byte(line - 1) + 2);
    document.set_selection(Selection::caret(at));
    assert!(
        world
            .editor()
            .perform(mdedit_app::toolbar::Action::RowBelow)
    );
    world.draw();
}

#[when(expr = "I insert a horizontal rule after line {int}")]
fn insert_a_rule(world: &mut Scenario, line: usize) {
    world.go_to_end_of(line);
    assert!(world.editor().perform(mdedit_app::toolbar::Action::Rule));
    world.draw();
}

#[when(expr = "I put the caret one character before the end of line {int}")]
fn caret_before_the_end(world: &mut Scenario, line: usize) {
    world.go_to_end_of(line);
    world.editor().press_left(false);
}

#[when("I press Ctrl+I")]
fn press_italic(world: &mut Scenario) {
    world.editor().apply_chord("i", false);
    world.draw();
}

#[when(expr = "I select the word {string}")]
fn select_word(world: &mut Scenario, chosen: String) {
    world.search("f", &chosen);
    world.draw();
    world.editor().apply_find_key(&Key::Next, false);
    world.editor().close_find();
    assert_eq!(world.editor().selected_text(), Some(chosen));
}

#[when("I copy the selection")]
fn copy(world: &mut Scenario) {
    world.editor().apply_chord("c", false);
}

#[when(expr = "I paste at the end of line {int}")]
fn paste(world: &mut Scenario, line: usize) {
    world.go_to_end_of(line);
    world.editor().apply_chord("v", false);
    world.draw();
}

#[when("I save")]
fn save(world: &mut Scenario) {
    world.editor().apply_chord("s", false);
    world.draw();
}

#[when("I undo")]
fn undo(world: &mut Scenario) {
    world.editor().apply_chord("z", false);
    world.draw();
}

#[when(expr = "I reopen the file as {string}")]
fn reopen_as(world: &mut Scenario, label: String) {
    let index = choice(&label);
    assert!(
        world.editor().reopen_with(index),
        "could not reopen as {label}"
    );
    world.draw();
}

#[when(expr = "I choose to save it as {string}")]
fn save_as_encoding(world: &mut Scenario, label: String) {
    let index = choice(&label);
    assert!(world.editor().save_with(index), "could not choose {label}");
}

fn choice(label: &str) -> usize {
    mdedit_file::choices()
        .iter()
        .position(|choice| choice.label == label)
        .unwrap_or_else(|| panic!("no encoding called {label}"))
}

// ---- find and replace ----

#[when(expr = "I search to replace {string} with {string}")]
fn search_to_replace(world: &mut Scenario, needle: String, with: String) {
    world.replacing(&needle, &with);
}

#[when("I press Replace")]
fn press_replace(world: &mut Scenario) {
    world.editor().replace_one();
    world.draw();
}

#[when("I press Replace All")]
fn press_replace_all(world: &mut Scenario) {
    world.editor().replace_all();
    world.draw();
}

#[when("I close the search bar")]
fn close_search(world: &mut Scenario) {
    world.editor().close_find();
    world.draw();
}

#[then(expr = "the search bar counts {int} matches")]
fn counts_matches(world: &mut Scenario, count: usize) {
    let bar = world.editor().find_bar().expect("the search bar is closed");
    assert_eq!(bar.matches().len(), count);
}

// ---- conflicts ----

#[given(expr = "I will answer {string} when asked about a changed file")]
fn will_answer(world: &mut Scenario, answer: String) {
    let answer = match answer.as_str() {
        "reload" => Conflict::Reload,
        "overwrite" => Conflict::Overwrite,
        "keep mine" | "cancel" => Conflict::Cancel,
        other => panic!("no such answer: {other}"),
    };
    world.answers.scripted.borrow_mut().push_back(answer);
}

#[then(expr = "I was asked about the change {word}")]
fn was_asked(world: &mut Scenario, moment: String) {
    let why = match moment.as_str() {
        "on-saving" => Conflicting::Saving,
        "on-returning" => Conflicting::Found,
        other => panic!("no such moment: {other}"),
    };
    assert_eq!(*world.answers.asked.borrow(), [why]);
}

#[then("I was not asked anything")]
fn was_not_asked(world: &mut Scenario) {
    assert_eq!(*world.answers.asked.borrow(), []);
}

// ---- what is in the file ----

#[then(expr = "the file {string} is byte for byte as it was")]
fn unchanged(world: &mut Scenario, name: String) {
    assert_eq!(world.on_disk(&name), world.given[&name]);
}

/// The whole file, compared as bytes: what was there, with `added` spliced in after `after` in the
/// file's own encoding.
#[then(expr = "the only change to {string} is {string} after {string}")]
fn only_change(world: &mut Scenario, name: String, added: String, after: String) {
    splice(world, &name, &added, &after);
}

#[then(expr = "the only change to {string} is a {word} line break, then {string}, after {string}")]
fn only_new_line(world: &mut Scenario, name: String, kind: String, added: String, after: String) {
    splice(world, &name, &format!("{}{added}", ending(&kind)), &after);
}

fn splice(world: &Scenario, name: &str, added: &str, after: &str) {
    let encoding = &world.encodings[name];
    let original = &world.given[name];
    let needle = encode(encoding, after, false);
    let found: Vec<usize> = (0..original.len())
        .filter(|&at| original[at..].starts_with(&needle))
        .collect();
    assert_eq!(found.len(), 1, "{after:?} has to pick out one place");
    let mut wanted = original.clone();
    let at = found[0] + needle.len();
    wanted.splice(at..at, encode(encoding, added, false));
    assert_eq!(world.on_disk(name), wanted);
}

#[then(expr = "the file {string} now holds, with no final line break:")]
fn file_holds(world: &mut Scenario, name: String, step: &Step) {
    let wanted = lines(step, "\n");
    let on_disk = String::from_utf8(world.on_disk(&name)).unwrap();
    assert_eq!(on_disk, wanted.strip_suffix('\n').unwrap());
}

#[then(expr = "the file {string} now holds:")]
fn file_holds_lines(world: &mut Scenario, name: String, step: &Step) {
    let on_disk = String::from_utf8(world.on_disk(&name)).unwrap();
    assert_eq!(on_disk, lines(step, "\n"));
}

#[then(expr = "the file {string} now holds, with Windows line breaks:")]
fn file_holds_windows_lines(world: &mut Scenario, name: String, step: &Step) {
    let on_disk = String::from_utf8(world.on_disk(&name)).unwrap();
    assert_eq!(on_disk, lines(step, "\r\n"));
}

#[then(expr = "the file {string} now holds, with old Mac line breaks:")]
fn file_holds_old_mac_lines(world: &mut Scenario, name: String, step: &Step) {
    let on_disk = String::from_utf8(world.on_disk(&name)).unwrap();
    assert_eq!(on_disk, lines(step, "\r"));
}

/// The bytes can be the same after a save, so this asks whether there was one.
#[then(expr = "the editor wrote the file {string}")]
fn was_written(world: &mut Scenario, name: String) {
    let modified = std::fs::metadata(world.path(&name))
        .unwrap()
        .modified()
        .unwrap();
    assert_ne!(modified, long_ago(), "{name} was never written");
}

// ---- what is in the editor ----

#[then(expr = "the document contains {string}")]
fn document_contains(world: &mut Scenario, text: String) {
    let document = world.editor().document().to_string();
    assert!(document.contains(&text), "{document:?}");
}

#[then(expr = "the document does not contain {string}")]
fn document_lacks(world: &mut Scenario, text: String) {
    let document = world.editor().document().to_string();
    assert!(!document.contains(&text), "{document:?}");
}

#[then("there are unsaved changes")]
fn unsaved(world: &mut Scenario) {
    assert!(world.editor().is_modified());
}

#[then("there are no unsaved changes")]
fn nothing_unsaved(world: &mut Scenario) {
    assert!(!world.editor().is_modified());
}

#[then("I am told the file could not be saved")]
fn told_not_saved(world: &mut Scenario) {
    let messages = world.messages.borrow();
    assert!(
        messages.iter().any(|m| m.starts_with("Could not save")),
        "{messages:?}"
    );
}

#[then("the editor knows the last run ended cleanly")]
fn ended_cleanly(world: &mut Scenario) {
    assert_eq!(world.ended_cleanly.get(), Some(true));
}

#[then("the editor knows the last run did not end cleanly")]
fn ended_badly(world: &mut Scenario) {
    assert_eq!(world.ended_cleanly.get(), Some(false));
}

// ---- what is on the screen ----

#[when("I switch between preview and source")]
fn switch_view(world: &mut Scenario) {
    world.editor().apply_chord("/", false);
    world.draw();
}

/// The text drawn inside the document area, one string per row, read off the frame's quads. Chrome
/// is outside that area, so a toolbar button cannot stand in for the document.
fn screen(world: &mut Scenario) -> Vec<String> {
    let editor = world.editor();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let area = editor.content_rect();
    let atlas = editor.atlas();
    let letters: HashMap<[u32; 2], char> = (' '..='\u{2500}')
        .flat_map(|c| {
            editor
                .text_backend()
                .lettered_keys(c)
                .filter_map(|key| atlas.get(key))
                .map(move |entry| ([entry.u, entry.v], c))
        })
        .collect();

    // Keyed by whole pixels, which the stub's metrics are.
    let mut rows: BTreeMap<i64, BTreeMap<i64, char>> = BTreeMap::new();
    for quad in quads {
        let [x, y, ..] = quad.rect;
        let at = [pixel(quad.uv[0]), pixel(quad.uv[1])].map(|texel| u32::try_from(texel).unwrap());
        if let Some(&letter) = letters.get(&at)
            && area.contains(x, y)
        {
            let column = pixel((x - area.left_edge()) / ADVANCE);
            rows.entry(pixel(y)).or_default().insert(column, letter);
        }
    }
    rows.into_values()
        .map(|row| {
            let mut line = String::new();
            for (column, letter) in row {
                while i64::try_from(line.chars().count()).unwrap() < column {
                    line.push(' ');
                }
                line.push(letter);
            }
            line
        })
        .collect()
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "window coordinates are small"
)]
fn pixel(value: f32) -> i64 {
    value.round() as i64
}

#[then(expr = "the screen shows {string}")]
fn screen_shows(world: &mut Scenario, text: String) {
    let screen = screen(world);
    assert!(screen.iter().any(|row| row.contains(&text)), "{screen:#?}");
}

#[then(expr = "the screen does not show {string}")]
fn screen_lacks(world: &mut Scenario, text: String) {
    let screen = screen(world);
    assert!(!screen.is_empty(), "nothing was drawn in the document area");
    assert!(!screen.iter().any(|row| row.contains(&text)), "{screen:#?}");
}

#[then(expr = "the preview is what is showing")]
fn previewing(world: &mut Scenario) {
    assert_eq!(world.editor().mode(), Mode::Preview);
}

/// A grid puts each row's cells on one line, and each column at the same place in every row.
#[then("the table is drawn as a grid with these cells:")]
fn drawn_as_grid(world: &mut Scenario, step: &Step) {
    let screen = screen(world);
    let mut columns: Option<Vec<usize>> = None;
    for cells in &step.table.as_ref().unwrap().rows {
        let found = screen
            .iter()
            .find_map(|row| {
                cells
                    .iter()
                    .map(|cell| row.find(cell.as_str()).map(|at| row[..at].chars().count()))
                    .collect::<Option<Vec<_>>>()
            })
            .unwrap_or_else(|| panic!("no row holds {cells:?}: {screen:#?}"));
        let first = columns.get_or_insert_with(|| found.clone());
        assert_eq!(&found, first, "the columns do not line up: {screen:#?}");
    }
}
