//! The caret never stands between the `\r` and the `\n` of a CRLF, where typing would split the
//! ending, and a lone `\r` ends a line as `\n` does (MDEDIT-244).
//!
//! The oracle is the LF document: every gesture is made on it and on the same text with other
//! endings, and the two must differ by the endings alone.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mdedit_app::config::Config;
use mdedit_app::editor::Editor;
use mdedit_app::field::Press;
use mdedit_app::hit;
use mdedit_app::view::Theme;
use mdedit_document::Selection;
use mdedit_offsets::{ByteOffset, ByteSpan};
use mdedit_session::Workspace;
use mdedit_text::{StyledRun, TextLayout, TextStyle};
use tempfile::TempDir;

use crate::stub;
use stub::Grid;

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 900.0;
/// How many clicks there have been, to time each apart from the last.
static CLICKS: AtomicU64 = AtomicU64::new(1);

/// CRLF, lone CR, and mixed. No `\r` here is followed by an empty line ended `\n`, which would make
/// the two one ending and a different document.
const ENDINGS: [&[&str]; 3] = [&["\r\n"], &["\r"], &["\r\n", "\n", "\r\n", "\r\n", "\n"]];

/// Documents as lines. The last line has no newline unless it is empty.
fn documents() -> Vec<Vec<String>> {
    let lines = |text: &str| text.split('\n').map(str::to_owned).collect::<Vec<_>>();
    vec![
        lines("one\ntwo\n"),
        lines("a longer line\n\nab\nanother longer one\nlast"),
        lines("- an item\n- another\n\n> quoted\n> more\n\ntail\n"),
        lines("```\ncode here\nx\n```\nafter\n"),
        lines("| a | b |\n| - | - |\n| cc | d |\n| e | ff |\nafter\n"),
        vec!["word ".repeat(30), "next".to_owned(), String::new()],
    ]
}

/// The document joined with `endings` in rotation.
fn join(lines: &[String], endings: &[&str]) -> String {
    let mut text = String::new();
    for (index, line) in lines.iter().enumerate() {
        text.push_str(line);
        if index + 1 < lines.len() {
            text.push_str(endings[index % endings.len()]);
        }
    }
    text
}

/// `text` with every ending written as `\n`, to compare with the LF document.
fn as_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// An offset as the offset it has in the LF document, so long as it is not inside an ending.
fn lf_offset(text: &str, at: usize) -> usize {
    assert!(!splits_a_crlf(text, at), "{at} splits a CRLF in {text:?}");
    as_lf(&text[..at]).len()
}

fn splits_a_crlf(text: &str, at: usize) -> bool {
    at > 0 && text[..at].ends_with('\r') && text[at..].starts_with('\n')
}

fn editor(text: &str, plain: bool) -> Editor<Grid> {
    let mut editor = Editor::new(text, Grid::new());
    if plain {
        editor.apply_chord("/", false);
    }
    editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor
}

fn place(editor: &mut Editor<Grid>, offset: usize) {
    editor
        .document_mut()
        .set_selection(Selection::caret(ByteOffset::new(offset)));
    editor.build_frame(WIDTH, HEIGHT, 1.0);
}

fn ends(editor: &Editor<Grid>) -> (usize, usize) {
    let selection = editor.document().selection();
    (selection.anchor().get(), selection.head().get())
}

/// Where the caret is drawn. Nowhere on a table's pipes, which no gesture can reach.
fn caret_point(editor: &mut Editor<Grid>) -> Option<(f32, f32)> {
    let caret = Theme::default().caret;
    let wanted = [caret.r, caret.g, caret.b, caret.a];
    let carets: Vec<(f32, f32)> = editor
        .build_frame(WIDTH, HEIGHT, 1.0)
        .iter()
        .filter(|quad| quad.colour == wanted && quad.rect[3] > quad.rect[2])
        .map(|quad| (quad.rect[0], quad.rect[1]))
        .collect();
    assert!(carets.len() <= 1, "expected one caret at most: {carets:?}");
    carets.first().copied()
}

#[derive(Debug, Clone, Copy)]
enum Gesture {
    End,
    ShiftEnd,
    Home,
    ClickPastEnd,
    Up,
    Down,
}

/// Makes `gesture` from `from`, and says where the selection and the drawn caret ended up.
fn make(editor: &mut Editor<Grid>, gesture: Gesture, from: usize) {
    place(editor, from);
    match gesture {
        Gesture::End => {
            editor.press_end(false);
        }
        Gesture::ShiftEnd => {
            editor.press_end(true);
        }
        Gesture::Home => {
            editor.press_home(false);
        }
        Gesture::ClickPastEnd => {
            let Some((_, top)) = caret_point(editor) else {
                return;
            };
            // Each its own click: presses close together count as a double click.
            let after = Duration::from_secs(10 * CLICKS.fetch_add(1, Ordering::Relaxed));
            assert!(editor.click_at_time(WIDTH - 30.0, top + 4.0, Instant::now() + after));
            editor.release_left();
        }
        Gesture::Up => {
            editor.move_caret(false, false);
        }
        Gesture::Down => {
            editor.move_caret(true, false);
        }
    }
}

/// Every gesture from every place in every document lands where it does in the LF document, the
/// caret is drawn in the same place, and typing there changes the same text.
#[test]
fn every_ending_behaves_as_lf_does() {
    use Gesture::{ClickPastEnd, Down, End, Home, ShiftEnd, Up};

    for lines in documents() {
        let lf = join(&lines, &["\n"]);
        for endings in ENDINGS {
            let other = join(&lines, endings);
            for plain in [false, true] {
                let mut expected = editor(&lf, plain);
                let mut found = editor(&other, plain);
                let places = (0..=other.len())
                    .filter(|&at| other.is_char_boundary(at) && !splits_a_crlf(&other, at));
                for from in places {
                    for gesture in [End, ShiftEnd, Home, ClickPastEnd, Up, Down] {
                        let context = format!("{gesture:?} from {from}, plain {plain}: {other:?}");
                        make(&mut expected, gesture, lf_offset(&other, from));
                        make(&mut found, gesture, from);
                        let (anchor, head) = ends(&found);
                        assert_eq!(
                            (lf_offset(&other, anchor), lf_offset(&other, head)),
                            ends(&expected),
                            "{context}"
                        );
                        assert_eq!(
                            caret_point(&mut found),
                            caret_point(&mut expected),
                            "{context}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn typing_after_end_keeps_every_ending_whole() {
    for (source, wanted) in [
        ("one\r\ntwo\r\n", "oneX\r\ntwo\r\n"),
        ("one\ntwo\n", "oneX\ntwo\n"),
        ("one\rtwo\r", "oneX\rtwo\r"),
        ("one\r\ntwo\n", "oneX\r\ntwo\n"),
        ("\r\ntwo\r\n", "X\r\ntwo\r\n"),
    ] {
        for plain in [false, true] {
            let mut editor = editor(source, plain);
            editor.press_end(false);
            editor.insert_text("X");
            assert_eq!(editor.document().to_string(), wanted, "plain {plain}");
        }
    }
}

#[test]
fn a_saved_crlf_file_keeps_its_endings() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("notes.md");
    std::fs::write(&path, "one\r\ntwo\r\n").unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path.clone());
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.build_frame(WIDTH, HEIGHT, 1.0);

    editor.press_end(false);
    editor.insert_text("X");
    editor.save();

    assert_eq!(std::fs::read(&path).unwrap(), b"oneX\r\ntwo\r\n");
}

/// Right to the end and Left back, over hard breaks, markers, a table and a fence: every stop is
/// outside a CRLF, and neither key sticks on the way.
#[test]
fn the_arrows_step_over_a_crlf_as_one() {
    let lf = "# Head\nhard  \nbreak\\\nand\n\n- item\n\n> quoted\n> more\n\n```\ncode\n```\n\n| a |\n| - |\n| b |\n\n**bold**\n";
    let crlf = lf.replace('\n', "\r\n");
    for plain in [false, true] {
        for extend in [false, true] {
            let mut expected = editor(lf, plain);
            let mut found = editor(&crlf, plain);
            for right in [true, false] {
                for step in 0..=lf.len() {
                    for editor in [&mut expected, &mut found] {
                        if right {
                            editor.press_right(extend);
                        } else {
                            editor.press_left(extend);
                        }
                        editor.build_frame(WIDTH, HEIGHT, 1.0);
                    }
                    let (_, head) = ends(&found);
                    assert_eq!(
                        lf_offset(&crlf, head),
                        ends(&expected).1,
                        "step {step}, right {right}, plain {plain}"
                    );
                }
            }
        }
    }
}

#[test]
fn backspace_and_delete_take_a_crlf_whole() {
    let mut editor = editor("one\r\ntwo\r\n", false);
    place(&mut editor, 5);
    editor.press_backspace();
    assert_eq!(editor.document().to_string(), "onetwo\r\n");

    place(&mut editor, 6);
    editor.press_delete();
    assert_eq!(editor.document().to_string(), "onetwo");
}

/// Removing what stood between a `\r` and a `\n` makes them one ending under the caret.
#[test]
fn deleting_between_two_endings_leaves_the_caret_outside_the_pair() {
    for forward in [false, true] {
        let mut editor = editor("a\rX\nb", true);
        if forward {
            place(&mut editor, 2);
            editor.press_delete();
        } else {
            place(&mut editor, 3);
            editor.press_backspace();
        }
        editor.insert_text("Y");
        assert_eq!(
            editor.document().to_string(),
            "aY\r\nb",
            "forward {forward}"
        );
    }
}

/// A selection handed in from outside, as a restored session's caret is.
#[test]
fn a_caret_set_inside_a_crlf_moves_out_of_it() {
    let mut editor = editor("one\r\ntwo\r\n", false);
    place(&mut editor, 4);
    assert_eq!(ends(&editor), (3, 3));
    editor.insert_text("X");
    assert_eq!(editor.document().to_string(), "oneX\r\ntwo\r\n");
    assert!(editor.document_mut().undo());
    assert_eq!(ends(&editor), (3, 3));
}

#[test]
fn double_and_triple_clicks_and_drags_stay_outside_a_crlf() {
    let text = "one.\r\n  \r\n\r\ntwo\r\n";
    for plain in [false, true] {
        for from in (0..=text.len()).filter(|&at| !splits_a_crlf(text, at)) {
            for presses in 1..=3 {
                let mut editor = editor(text, plain);
                place(&mut editor, from);
                let Some((x, top)) = caret_point(&mut editor) else {
                    continue;
                };
                let now = Instant::now();
                for x in [x, WIDTH - 30.0] {
                    for _ in 0..presses {
                        editor.click_at_time(x, top + 4.0, now);
                    }
                    let check = |editor: &Editor<Grid>| {
                        let (anchor, head) = ends(editor);
                        assert!(!splits_a_crlf(text, anchor), "{from} x{presses}");
                        assert!(!splits_a_crlf(text, head), "{from} x{presses}");
                    };
                    check(&editor);
                    for to in [(0.0, 0.0), (WIDTH - 30.0, HEIGHT - 30.0)] {
                        editor.drag_to(to.0, to.1);
                        check(&editor);
                    }
                    editor.release_left();
                }
            }
        }
    }
}

#[test]
fn find_and_go_to_line_land_outside_a_crlf() {
    let mut editor = editor("one\r\ntwo\r\n", false);
    editor.apply_chord("g", false);
    editor.press_find(&Press::Text("2".to_owned()), false);
    assert!(editor.go_to_line());
    assert_eq!(ends(&editor), (5, 5));

    editor.apply_chord("f", false);
    editor.press_find(&Press::Text("one".to_owned()), false);
    editor.find_next();
    assert_eq!(ends(&editor), (0, 3));
}

/// The hit test's own answer, before anything moves a caret out of a pair: a row ends before the
/// `\r\n` and before a lone `\r`.
#[test]
fn a_point_past_a_rows_text_is_before_its_line_ending() {
    for text in ["one\r\ntwo", "one\rtwo", "one\ntwo"] {
        let runs = [StyledRun::from_buffer(
            text,
            TextStyle::body(16.0),
            ByteSpan::new(ByteOffset::ZERO, ByteOffset::new(text.len())),
        )];
        let layout = Grid::new().layout(&runs, WIDTH).unwrap();
        let chunk = hit::Chunk {
            layout: &layout,
            text,
            start: ByteOffset::ZERO,
            base: ByteOffset::ZERO,
            grid: None,
        };
        let (offset, _) = hit::offset_at(&chunk, 2, 1.0, WIDTH);
        assert_eq!(offset.get(), 3, "{text:?}");
    }
}

/// A lone `\r` is one ending on its own, so a step over it takes nothing with it.
#[test]
fn right_and_delete_take_a_lone_cr_alone() {
    let mut editor = editor("one\rtwo", false);
    place(&mut editor, 3);
    editor.press_right(false);
    assert_eq!(ends(&editor), (4, 4));

    place(&mut editor, 3);
    editor.press_delete();
    assert_eq!(editor.document().to_string(), "onetwo");
}

/// Every quad of a frame with the gutter on and the fence's colours in.
fn frame(editor: &mut Editor<Grid>) -> Vec<([f32; 4], [f32; 4])> {
    editor.build_frame(WIDTH, HEIGHT, 1.0);
    let _ = editor.await_highlights(Duration::from_secs(30));
    editor
        .build_frame(WIDTH, HEIGHT, 1.0)
        .iter()
        .map(|quad| (quad.rect, quad.colour))
        .collect()
}

fn numbered(text: &str) -> Editor<Grid> {
    let mut editor = Editor::new(text, Grid::new());
    editor.with_config(Config {
        line_numbers: true,
        ..Config::default()
    });
    editor
}

const DOCUMENT: [&str; 15] = [
    "# Head",
    "under",
    "",
    "```rust",
    "// a comment",
    "let x = 1;",
    "```",
    "",
    "| a | b |",
    "| - | - |",
    "| c | d |",
    "",
    "> quoted",
    "- item",
    "last",
];

/// The gutter, the fence and the table are drawn as the LF file draws them (MDEDIT-249).
#[test]
fn a_lone_cr_file_draws_as_the_lf_file_does() {
    let mut expected = numbered(&DOCUMENT.join("\n"));
    let mut found = numbered(&DOCUMENT.join("\r"));
    assert_eq!(frame(&mut found), frame(&mut expected));
}

/// Go to Line, a triple click there and Down through everything after it (MDEDIT-249).
#[test]
fn a_lone_cr_file_counts_the_lines_the_lf_file_has() {
    for line in 1..=DOCUMENT.len() {
        let mut expected = numbered(&DOCUMENT.join("\n"));
        let mut found = numbered(&DOCUMENT.join("\r"));
        for editor in [&mut expected, &mut found] {
            editor.build_frame(WIDTH, HEIGHT, 1.0);
            editor.apply_chord("g", false);
            editor.press_find(&Press::Text(line.to_string()), false);
            assert!(editor.go_to_line());
        }
        assert_eq!(ends(&found), ends(&expected), "go to line {line}");

        // Fresh editors, because the Go to Line box has a caret of its own.
        let at = ends(&found).1;
        let mut expected = numbered(&DOCUMENT.join("\n"));
        let mut found = numbered(&DOCUMENT.join("\r"));
        let mut clicked = Vec::new();
        for editor in [&mut expected, &mut found] {
            place(editor, at);
            let Some((x, top)) = caret_point(editor) else {
                continue;
            };
            let now = Instant::now() + Duration::from_secs(10);
            for _ in 0..3 {
                editor.click_at_time(x + 1.0, top + 4.0, now);
            }
            editor.release_left();
            clicked.push(ends(editor));
        }
        assert_eq!(clicked.first(), clicked.last(), "triple click on {line}");

        for step in 0..DOCUMENT.len() {
            for editor in [&mut expected, &mut found] {
                let head = ends(editor).1;
                make(editor, Gesture::Down, head);
            }
            assert_eq!(ends(&found), ends(&expected), "down {step} from {line}");
        }
    }
}

/// Enter in a mostly-CR file writes `\r`, which in front of an `\n` would be no new line at all.
#[test]
fn enter_and_paste_never_join_two_endings_into_one() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("mixed.md");
    std::fs::write(&path, "a\rb\rc\nd").unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.build_frame(WIDTH, HEIGHT, 1.0);

    place(&mut editor, 5);
    editor.insert_newline();
    assert_eq!(editor.document().to_string(), "a\rb\rc\n\nd");

    place(&mut editor, 2);
    editor.insert_text("\nx");
    assert_eq!(editor.document().to_string(), "a\r\rxb\rc\n\nd");
}
