//! Clicking inside a table drawn as a grid (MDEDIT-126).
//!
//! `tests/table.rs` covers the assembler and the row mapping in isolation. This drives the whole
//! editor — parse, chunk, lay out, hit-test, draw — because both bugs the first manual look found
//! were in the joins between those, where a unit test on either side of a join saw nothing.
//!
//! **The invariant is that the two agree**: the byte a click resolves to, and the place the caret is
//! then drawn. Either alone can be right while the pair is useless, which is exactly what shipped —
//! clicks landed on the correct byte and the caret was drawn on the trailing empty row.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use mdedit_app::editor::Editor;
use mdedit_app::field::Press;
use mdedit_app::find::Key;
use mdedit_app::view::Theme;
use mdedit_document::Selection;
use mdedit_offsets::{Affinity, ByteOffset};

use crate::stub;
use stub::{ADVANCE, Grid, LINE_HEIGHT, MARGIN};

const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 600.0;

/// The narrow table from the manual fixture: two columns, a one-character first column.
const DOC: &str = "| a | bb |\n| --- | --- |\n| 1 | 2 |\n";

/// Where the text of column zero starts: in from its box's left border.
fn first_column() -> f32 {
    mdedit_app::table::PADDING_X
}

/// Where the text of column one starts: past column zero's whole box, then in from its own border.
/// Column zero holds a single character in every row.
fn second_column() -> f32 {
    ADVANCE + mdedit_app::table::PADDING_X * 3.0
}

/// How tall a ruled row is: a line of text with a padding above and below.
fn row_height() -> f32 {
    LINE_HEIGHT + mdedit_app::table::PADDING_Y * 2.0
}

fn editor() -> Editor<Grid> {
    let mut editor = Editor::new(DOC, Grid::new());
    editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor
}

/// The top-left of the text, in window coordinates.
fn origin() -> (f32, f32) {
    (MARGIN, MARGIN + mdedit_app::toolbar::HEIGHT)
}

/// Middle of ruled row `row`, `x` pixels from the table's left edge.
fn at(x: f32, row: usize) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss, reason = "small test coordinates")]
    (
        origin().0 + x,
        row_height().mul_add(row as f32, origin().1) + row_height() / 2.0,
    )
}

/// Where the caret is drawn, as an offset from the top-left of the text.
fn caret_at(editor: &mut Editor<Grid>) -> (f32, f32) {
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let caret = Theme::default().caret;
    let rect = quads
        .iter()
        .find(|quad| {
            quad.colour[0] == caret.r
                && quad.colour[1] == caret.g
                && quad.colour[2] == caret.b
                && quad.colour[3] == caret.a
        })
        .map(|quad| quad.rect)
        .expect("the caret is drawn");
    (rect[0] - origin().0, rect[1] - origin().1)
}

/// Clicks at `x` on visual `row` and reports the byte it landed on and where the caret went.
fn click(editor: &mut Editor<Grid>, x: f32, row: usize) -> (usize, (f32, f32)) {
    let (px, py) = at(x, row);
    editor.click(px, py);
    (editor.document().selection().head().get(), caret_at(editor))
}

/// **The bug the first manual look found, in the join.** The click resolved to the right byte all
/// along; the caret was drawn by a *second* newline count, which a grid breaks because it drops the
/// delimiter row. Every cell below the header put the caret on the trailing empty line instead.
#[test]
fn the_caret_is_drawn_in_the_cell_that_was_clicked() {
    let mut editor = editor();
    let (first, second) = (first_column(), second_column());

    let (head, caret) = click(&mut editor, first + 2.0, 0);
    assert_eq!(&DOC[head..=head], "a");
    assert_eq!(caret, (first, 0.0), "header, first column");

    let (head, caret) = click(&mut editor, second + 2.0, 0);
    assert_eq!(&DOC[head..head + 2], "bb");
    assert_eq!(caret, (second, 0.0), "header, second column");

    let (head, caret) = click(&mut editor, first + 2.0, 1);
    assert_eq!(&DOC[head..=head], "1");
    assert_eq!(caret, (first, row_height()), "body, first column");

    let (head, caret) = click(&mut editor, second + 2.0, 1);
    assert_eq!(&DOC[head..=head], "2");
    assert_eq!(caret, (second, row_height()), "body, second column");
}

/// The quads drawn in [`Theme::line`] — the table's rules and the wash behind its header.
fn rules(editor: &mut Editor<Grid>) -> Vec<[f32; 4]> {
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let line = Theme::default().line;
    quads
        .iter()
        .filter(|quad| {
            quad.colour[0] == line.r
                && quad.colour[1] == line.g
                && quad.colour[2] == line.b
                && quad.colour[3] == line.a
        })
        .map(|quad| quad.rect)
        .collect()
}

/// A table is ruled: a line at every row boundary, one at every column boundary, and a wash behind
/// the header. Two columns and two rows means three vertical rules and three horizontal ones.
#[test]
fn a_table_is_ruled_around_every_cell() {
    let mut editor = editor();
    let drawn = rules(&mut editor);

    let width = second_column() + ADVANCE * 2.0 + mdedit_app::table::PADDING_X;
    let (left, top) = origin();

    let wash = drawn
        .iter()
        .find(|rect| rect[3] == row_height())
        .expect("the header row has a wash behind it");
    assert_eq!(
        (wash[0], wash[1], wash[2]),
        (left, top, width),
        "the wash covers the header row, the full width of the table"
    );

    let horizontal: Vec<f32> = drawn
        .iter()
        .filter(|rect| rect[2] == width && rect[3] != row_height())
        .map(|rect| rect[1] - top)
        .collect();
    assert_eq!(
        horizontal,
        vec![0.0, row_height(), row_height() * 2.0],
        "above the header, between the rows, and under the last"
    );

    let vertical: Vec<f32> = drawn
        .iter()
        .filter(|rect| rect[3] == row_height() * 2.0)
        .map(|rect| rect[0] - left)
        .collect();
    assert_eq!(
        vertical,
        vec![0.0, ADVANCE + mdedit_app::table::PADDING_X * 2.0, width],
        "both outer edges and the one between the columns"
    );
}

/// **`Ctrl+/` rules nothing.** Plain mode exists to show the bytes, and the bytes of a table are
/// pipe rows — a border round them would be the mode failing at the one thing it is for.
#[test]
fn plain_mode_draws_no_rules() {
    let mut editor = editor();
    assert!(!rules(&mut editor).is_empty(), "ruled in preview");

    editor.toggle_mode();
    assert!(rules(&mut editor).is_empty(), "and not in plain");
}

/// The delimiter row is not a row, so the row under the header is the body — not `| --- |`.
#[test]
fn the_row_below_the_header_is_the_body_row() {
    let mut editor = editor();
    let (head, _) = click(&mut editor, first_column() + 2.0, 1);

    assert!(
        !DOC[head..].starts_with("---"),
        "the delimiter row is drawn as nothing and cannot be clicked into"
    );
}

// ---- a table that is wider than the window (MDEDIT-224) ----

/// Long enough, in one cell, that no window of this width holds it on a line. No word is longer than
/// seven characters, so every column can shrink to a few words wide.
const LONG: &str = "| Key | Notes |\n| --- | --- |\n| a | alpha beta gamma delta epsilon zeta theta iota kappa lambda omicron sigma tau |\n";
const NARROW: f32 = 320.0;

fn editor_for(doc: &str, wrap: bool) -> Editor<Grid> {
    let mut editor = Editor::new(doc, Grid::new());
    editor.set_wrap(wrap);
    editor.build_frame(NARROW, HEIGHT, 1.0);
    editor
}

/// The table's right edge and the y of each horizontal rule, from the rules drawn.
fn extent(editor: &mut Editor<Grid>) -> (f32, Vec<f32>) {
    let quads = editor.build_frame(NARROW, HEIGHT, 1.0);
    let line = Theme::default().line;
    let rects: Vec<[f32; 4]> = quads
        .iter()
        .filter(|quad| quad.colour == [line.r, line.g, line.b, line.a])
        .map(|quad| quad.rect)
        .collect();
    // A horizontal rule runs the table's whole width, so the widest rect is the table's.
    let table_width = rects.iter().map(|rect| rect[2]).fold(0.0_f32, f32::max);
    let right = origin().0 + table_width;
    let mut ys: Vec<f32> = rects
        .iter()
        .filter(|rect| rect[2] == table_width && rect[3] < 2.0)
        .map(|rect| rect[1])
        .collect();
    ys.sort_by(f32::total_cmp);
    (right, ys)
}

#[test]
fn with_wrap_on_a_wide_table_fits_the_window_and_its_long_row_is_taller() {
    let mut editor = editor_for(LONG, true);
    let (right, ys) = extent(&mut editor);

    assert!(
        right <= NARROW - MARGIN + 0.5,
        "the last column's right edge {right} is past the window's {}",
        NARROW - MARGIN
    );
    let heights: Vec<f32> = ys.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(heights.len(), 2, "two rows: {ys:?}");
    assert_eq!(heights[0], row_height());
    assert!(
        heights[1] > row_height() + LINE_HEIGHT - 1.0,
        "the long cell wraps onto more than one line: {heights:?}"
    );
}

/// With wrap off nothing changes: the column is as wide as its widest cell, and the table pans.
#[test]
fn with_wrap_off_a_wide_table_keeps_its_unwrapped_width() {
    let mut editor = editor_for(LONG, false);
    let (right, ys) = extent(&mut editor);

    let notes = LONG
        .lines()
        .nth(2)
        .unwrap()
        .split('|')
        .nth(2)
        .unwrap()
        .trim();
    // `Key` is three characters, and each column has padding on both sides.
    #[allow(clippy::cast_precision_loss, reason = "a short string")]
    let expected =
        ADVANCE * (3 + notes.chars().count()) as f32 + mdedit_app::table::PADDING_X * 4.0;
    assert_eq!(right - origin().0, expected);
    let heights: Vec<f32> = ys.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert_eq!(heights, vec![row_height(), row_height()]);
}

/// A table that fits is laid out by the same arithmetic whether wrapping is on or off.
#[test]
fn a_table_that_fits_is_laid_out_the_same_with_wrap_on_and_off() {
    let mut on = editor_for(DOC, true);
    let mut off = editor_for(DOC, false);
    assert_eq!(extent(&mut on), extent(&mut off));
    assert_eq!(
        on.build_frame(NARROW, HEIGHT, 1.0),
        off.build_frame(NARROW, HEIGHT, 1.0)
    );
}

/// **A click on a wrapped cell's second line lands on a byte of that line**, and the caret is drawn
/// there — a point derived from the drawn rules rather than hard-coded.
#[test]
fn a_click_on_the_second_visual_line_of_a_wrapped_cell_lands_on_it() {
    let mut editor = editor_for(LONG, true);
    let (_, ys) = extent(&mut editor);
    let row_top = ys[1];
    let table_right = extent(&mut editor).0;
    let x = f32::midpoint(origin().0, table_right);

    let click_line = |editor: &mut Editor<Grid>, line: f32| {
        let y = row_top + mdedit_app::table::PADDING_Y + LINE_HEIGHT * (line + 0.5);
        editor.click(x, y);
        let quads = editor.build_frame(NARROW, HEIGHT, 1.0);
        let caret = Theme::default().caret;
        let rect = quads
            .iter()
            .find(|quad| quad.colour == [caret.r, caret.g, caret.b, caret.a])
            .map(|quad| quad.rect)
            .expect("the caret is drawn");
        (
            editor.document().selection().head().get(),
            (rect[0], rect[1]),
        )
    };
    let (first, first_caret) = click_line(&mut editor, 0.0);
    let (second, second_caret) = click_line(&mut editor, 1.0);

    assert!(
        second > first,
        "{second} should be later in the cell than {first}"
    );
    let notes = LONG.find("alpha").unwrap();
    let cell_end = LONG.rfind('|').unwrap() + 1;
    assert!(
        first >= notes && second > notes && second <= cell_end,
        "both clicks are inside the Notes cell: {first} and {second} of {notes}..{cell_end}"
    );
    assert!(
        second_caret.1 >= first_caret.1 + LINE_HEIGHT - 1.0,
        "the caret should be drawn a line lower: {first_caret:?} then {second_caret:?}"
    );
}

/// **The top of a wrapped line belongs to that line**, not to the baseline above it: a click a pixel
/// or two below the top of line two is nearer line one's baseline, and must still land on line two.
/// The point is derived from where the row's lines are drawn.
#[test]
fn a_click_just_below_the_top_of_a_wrapped_line_lands_on_that_line() {
    let mut editor = editor_for(LONG, true);
    let (_, ys) = extent(&mut editor);
    let x = f32::midpoint(origin().0, extent(&mut editor).0);
    let y_of =
        |line: f32, below: f32| ys[1] + mdedit_app::table::PADDING_Y + LINE_HEIGHT * line + below;

    editor.click(x, y_of(0.0, LINE_HEIGHT / 2.0));
    let middle = editor.document().selection().head().get();
    editor.build_frame(NARROW, HEIGHT, 1.0);
    editor.click(x, y_of(1.0, 2.0));
    let top_of_second = editor.document().selection().head().get();
    editor.build_frame(NARROW, HEIGHT, 1.0);
    editor.click(x, y_of(1.0, LINE_HEIGHT / 2.0));
    let middle_of_second = editor.document().selection().head().get();

    assert!(
        top_of_second > middle,
        "{top_of_second} should be past {middle}"
    );
    assert_eq!(
        top_of_second, middle_of_second,
        "the top and the middle of the second line are the same line"
    );
}

/// **A lone column takes exactly the room there is, and its cell wraps at the column's width plus a
/// pixel.** The window is chosen so the column's text is a whole number of glyphs wide: 32 of them,
/// so the 64-character cell is two lines — and three if the slack were taken off instead of added.
#[test]
fn a_lone_column_fills_the_window_and_wraps_at_its_width() {
    const WINDOW: f32 = 324.0;
    let text = format!("{}aaaaaaaa", "aaaaaaa ".repeat(7));
    assert_eq!(text.len(), 64);
    let doc = format!("| N |\n| --- |\n| {text} |\n");
    let mut editor = Editor::new(&doc, Grid::new());
    editor.build_frame(WINDOW, HEIGHT, 1.0);
    let quads = editor.build_frame(WINDOW, HEIGHT, 1.0);
    let line = Theme::default().line;
    let rects: Vec<[f32; 4]> = quads
        .iter()
        .filter(|quad| quad.colour == [line.r, line.g, line.b, line.a])
        .map(|quad| quad.rect)
        .collect();
    let width = rects.iter().map(|rect| rect[2]).fold(0.0_f32, f32::max);
    assert!(
        (width - (WINDOW - MARGIN * 2.0)).abs() < 0.01,
        "the column fills the content width: {width}"
    );
    let mut ys: Vec<f32> = rects
        .iter()
        .filter(|rect| rect[2] == width && rect[3] < 2.0)
        .map(|rect| rect[1])
        .collect();
    ys.sort_by(f32::total_cmp);
    let body = ys[2] - ys[1];
    assert_eq!(body, LINE_HEIGHT * 2.0 + mdedit_app::table::PADDING_Y * 2.0);
}

// ---- Up, Down and selecting inside a wrapped cell (MDEDIT-225, MDEDIT-226) ----

/// A second body row under the long one, so Down has somewhere to leave to.
const BELOW: &str = "| Key | Notes |\n| --- | --- |\n| a | alpha beta gamma delta epsilon zeta theta iota kappa lambda omicron sigma tau |\n| b | omega |\n";

/// Two cells in one row, the left shorter than the right but still wrapped.
const UNEVEN: &str = "| Left | Right |\n| --- | --- |\n| one two three four five six | alpha beta gamma delta epsilon zeta theta iota kappa lambda omicron sigma tau upsilon phi chi psi |\n| b | omega |\n";

fn caret_rect(editor: &mut Editor<Grid>) -> [f32; 4] {
    let quads = editor.build_frame(NARROW, HEIGHT, 1.0);
    let caret = Theme::default().caret;
    quads
        .iter()
        .find(|quad| quad.colour == [caret.r, caret.g, caret.b, caret.a])
        .map(|quad| quad.rect)
        .expect("the caret is drawn")
}

fn put_caret(editor: &mut Editor<Grid>, offset: usize) {
    editor
        .document_mut()
        .set_selection(Selection::caret(ByteOffset::new(offset)));
    editor.build_frame(NARROW, HEIGHT, 1.0);
}

fn press(editor: &mut Editor<Grid>, down: bool) -> (usize, [f32; 4]) {
    assert!(editor.move_caret(down, false));
    (
        editor.document().selection().head().get(),
        caret_rect(editor),
    )
}

/// Presses Down until the caret is no longer in `cell`, returning how many it took and where it went.
fn presses_to_leave(
    editor: &mut Editor<Grid>,
    cell: std::ops::Range<usize>,
    down: bool,
) -> (usize, usize) {
    for count in 1..20 {
        let (head, _) = press(editor, down);
        if !cell.contains(&head) {
            return (count, head);
        }
    }
    panic!("the caret never left the cell");
}

#[test]
fn down_in_a_wrapped_cell_goes_to_its_next_line_and_then_to_the_next_row() {
    let mut editor = editor_for(BELOW, true);
    let notes = BELOW.find("alpha").unwrap();
    let end = BELOW.find(" |\n| b").unwrap();
    put_caret(&mut editor, notes);
    let first = caret_rect(&mut editor);

    let (head, second) = press(&mut editor, true);
    assert!(
        (notes..=end).contains(&head) && head > notes,
        "{head} is on the cell's second line"
    );
    assert!(
        (second[1] - first[1] - LINE_HEIGHT).abs() < 0.01,
        "one line lower, not a whole row: {first:?} then {second:?}"
    );

    let (count, landed) = presses_to_leave(&mut editor, notes..end + 1, true);
    assert!(count >= 2, "the cell has more than two lines: {count}");
    assert!(
        landed >= BELOW.rfind("| b").unwrap(),
        "Down from the last line enters the next table row, got {landed}"
    );
}

#[test]
fn up_in_a_wrapped_cell_mirrors_down() {
    let mut editor = editor_for(BELOW, true);
    let notes = BELOW.find("alpha").unwrap();
    let end = BELOW.find(" |\n| b").unwrap();
    put_caret(&mut editor, BELOW.rfind("omega").unwrap());
    let (head, _) = press(&mut editor, false);
    assert!(
        head <= end && head > notes + 20,
        "Up from the row below lands on the cell's last line, not its first: {head}"
    );

    let (count, landed) = presses_to_leave(&mut editor, notes..end + 1, false);
    assert!(count >= 2, "the cell has several lines to climb: {count}");
    assert!(
        landed < notes,
        "Up from the first line leaves the cell, got {landed}"
    );
}

/// **The caret's own cell decides where the row ends**, not the tallest cell beside it: Down from the
/// last line of a shorter cell is the next table row, not the empty space under it.
#[test]
fn down_from_a_shorter_wrapped_cell_leaves_the_row_at_its_own_last_line() {
    let mut editor = editor_for(UNEVEN, true);
    let left = UNEVEN.find("one").unwrap();
    let left_end = left + "one two three four five six".len();
    let right = UNEVEN.find("alpha").unwrap();
    let right_end = UNEVEN.find(" |\n| b").unwrap();
    put_caret(&mut editor, left);

    let (down_left, landed) = presses_to_leave(&mut editor, left..left_end + 1, true);
    assert!(down_left >= 2, "the left cell wraps: {down_left}");

    // A fresh editor: the column Down remembers belongs to the first one.
    let mut editor = editor_for(UNEVEN, true);
    put_caret(&mut editor, right);
    let (down_right, _) = presses_to_leave(&mut editor, right..right_end + 1, true);
    assert!(
        down_right > down_left,
        "the right cell is the taller one: {down_right} against {down_left}"
    );
    assert!(
        landed >= UNEVEN.rfind("| b").unwrap(),
        "the next row, not the right-hand cell: {landed}"
    );
}

#[test]
fn up_then_down_in_a_wrapped_cell_returns_to_the_same_offset() {
    let mut editor = editor_for(BELOW, true);
    let (_, ys) = extent(&mut editor);
    let x = f32::midpoint(origin().0, extent(&mut editor).0) + 7.0;
    let y = ys[1] + mdedit_app::table::PADDING_Y + LINE_HEIGHT * 1.5;
    editor.click(x, y);
    editor.build_frame(NARROW, HEIGHT, 1.0);
    let start = editor.document().selection().head().get();
    let start_caret = caret_rect(&mut editor);

    let (up, up_caret) = press(&mut editor, false);
    assert!(up < start);
    assert!(up_caret[1] < start_caret[1]);
    let (down, down_caret) = press(&mut editor, true);
    assert_eq!(down, start);
    assert_eq!(down_caret, start_caret);
}

/// The tint drawn under a selection, as the rects of the quads in the selection colour.
fn tints(editor: &mut Editor<Grid>) -> Vec<[f32; 4]> {
    let quads = editor.build_frame(NARROW, HEIGHT, 1.0);
    let colour = Theme::default().selection;
    quads
        .iter()
        .filter(|quad| quad.colour == [colour.r, colour.g, colour.b, colour.a])
        .map(|quad| quad.rect)
        .collect()
}

#[test]
fn a_selection_across_a_wrapped_cells_lines_is_tinted_one_band_per_line() {
    let mut editor = editor_for(BELOW, true);
    let (_, ys) = extent(&mut editor);
    let notes = BELOW.find("alpha").unwrap();
    put_caret(&mut editor, notes);
    let left = caret_rect(&mut editor)[0];
    put_caret(&mut editor, notes + 6);
    let anchor_x = caret_rect(&mut editor)[0];
    let (head, _) = press(&mut editor, true);
    let head_x = caret_rect(&mut editor)[0];
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(notes + 6),
        ByteOffset::new(head),
    ));

    let bands = tints(&mut editor);
    assert_eq!(bands.len(), 2, "one band per line: {bands:?}");
    let (first, second) = (bands[0], bands[1]);
    assert!(
        (first[0] - anchor_x).abs() < 0.01,
        "the first band starts at the anchor: {first:?} against {anchor_x}"
    );
    assert!(
        (second[0] - left).abs() < 0.01 && (second[0] + second[2] - head_x).abs() < 0.01,
        "the second runs from the cell's left to the head: {second:?}, {left}..{head_x}"
    );
    assert!(
        first[0] + first[2] > second[0] + second[2],
        "the first band runs to the end of its line, past where the second stops"
    );
    assert!(
        (first[1] - ys[1]).abs() < 0.01,
        "the first band starts at the row's top"
    );
    assert!(
        (second[1] - first[1] - (mdedit_app::table::PADDING_Y + LINE_HEIGHT)).abs() < 0.01,
        "the second band is the next line down: {first:?}, {second:?}"
    );
    assert!(
        (first[1] + first[3] - second[1]).abs() < 0.01,
        "the bands meet, they do not overlap or leave a gap"
    );
}

/// A row that did not wrap is tinted as one rectangle, exactly as before.
#[test]
fn a_selection_in_a_row_that_did_not_wrap_is_one_band() {
    let mut editor = editor_for(BELOW, true);
    put_caret(&mut editor, BELOW.rfind("omega").unwrap());
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(BELOW.rfind("omega").unwrap()),
        ByteOffset::new(BELOW.rfind("omega").unwrap() + 3),
    ));
    assert_eq!(tints(&mut editor).len(), 1);
}

/// A selection running on past the row reads as covering the line break: the last band is a little
/// wider than its text, and, being the row's last line, reaches the row's bottom edge.
#[test]
fn a_selection_running_past_a_wrapped_row_runs_its_last_band_to_the_row_edge() {
    let mut editor = editor_for(BELOW, true);
    let (_, ys) = extent(&mut editor);
    let notes = BELOW.find("alpha").unwrap();
    let end = BELOW.find(" |\n| b").unwrap();
    put_caret(&mut editor, end);
    let end_x = caret_rect(&mut editor)[0];
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(notes + 6),
        ByteOffset::new(BELOW.rfind("omega").unwrap()),
    ));

    let bands: Vec<[f32; 4]> = tints(&mut editor)
        .into_iter()
        .filter(|rect| rect[1] < ys[2])
        .collect();
    let last = bands.last().copied().unwrap();
    assert!(
        bands.len() > 2,
        "every line of the cell is tinted: {bands:?}"
    );
    assert!(
        last[0] + last[2] > end_x + 1.0,
        "wider than the text it covers: {last:?} against {end_x}"
    );
    assert!(
        (last[1] + last[3] - ys[2]).abs() < 0.01,
        "the last band reaches the row's bottom: {last:?} against {}",
        ys[2]
    );
}

/// **A caret that belongs to the end of a line is on that line.** Up and Down count lines from where
/// the caret is drawn, so an upstream caret on the first byte of a continuation must not be moved as
/// if it were a line higher or lower than it looks.
#[test]
fn down_and_up_count_from_where_an_upstream_caret_is_drawn() {
    let mut editor = editor_for(BELOW, true);
    let notes = BELOW.find("alpha").unwrap();
    put_caret(&mut editor, notes);
    let (second_line, _) = press(&mut editor, true);
    for affinity in [Affinity::Upstream, Affinity::Downstream] {
        editor
            .document_mut()
            .set_selection(Selection::caret(ByteOffset::new(second_line)).with_affinity(affinity));
        let drawn = caret_rect(&mut editor);
        let (_, below) = press(&mut editor, true);
        assert!(
            (below[1] - drawn[1] - LINE_HEIGHT).abs() < 0.01,
            "{affinity:?}: Down is the next line: {drawn:?} then {below:?}"
        );
        editor
            .document_mut()
            .set_selection(Selection::caret(ByteOffset::new(second_line)).with_affinity(affinity));
        editor.build_frame(NARROW, HEIGHT, 1.0);
        let (_, above) = press(&mut editor, false);
        assert!(
            (drawn[1] - above[1] - LINE_HEIGHT).abs() < 0.01,
            "{affinity:?}: Up is the line before: {above:?} then {drawn:?}"
        );
    }
}

/// A table with an empty cell under a wrapped one: the empty cell has no glyphs and so no lines of
/// its own, and Up and Down leave it for the rows beside it.
const EMPTY: &str = "| Key | Notes |\n| --- | --- |\n| a | alpha beta gamma delta epsilon zeta theta iota kappa lambda omicron sigma tau |\n|  | omega |\n| c | z |\n";

#[test]
fn up_and_down_leave_an_empty_cell_for_the_rows_beside_it() {
    let mut editor = editor_for(EMPTY, true);
    let empty = EMPTY.find("|  |").unwrap() + 2;
    put_caret(&mut editor, empty);
    let (down, _) = press(&mut editor, true);
    assert!(
        down >= EMPTY.rfind("| c").unwrap(),
        "Down is the row below: {down}"
    );
    put_caret(&mut editor, empty);
    editor.click(0.0, 0.0);
    put_caret(&mut editor, empty);
    let (up, _) = press(&mut editor, false);
    let above = EMPTY.find("| a").unwrap();
    assert!(
        (above..empty - 2).contains(&up),
        "Up is the row above, in its first column: {up}"
    );
}

/// The find highlights take the same per-line shape as a selection does.
#[test]
fn a_search_match_across_a_wrapped_cells_lines_is_lit_one_band_per_line() {
    let mut editor = editor_for(BELOW, true);
    editor.apply_chord("f", false);
    editor.apply_find_key(
        &Key::Edit(Press::Text(
            "alpha beta gamma delta epsilon zeta theta iota".to_owned(),
        )),
        false,
    );
    let quads = editor.build_frame(NARROW, HEIGHT, 1.0);
    let colour = Theme::default().find_match;
    let mut bands: Vec<[f32; 4]> = quads
        .iter()
        .filter(|quad| quad.colour == [colour.r, colour.g, colour.b, colour.a])
        .map(|quad| quad.rect)
        .collect();
    bands.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert!(bands.len() >= 2, "one band per line: {bands:?}");
    assert!(
        bands
            .windows(2)
            .all(|pair| pair[1][1] > pair[0][1] + LINE_HEIGHT - 1.0),
        "each on its own line: {bands:?}"
    );
}

/// Selecting from the second line of one cell into the first line of the next in the same row: the
/// right-hand cell's first line shares a band's row with nothing of the left cell's.
#[test]
fn a_selection_from_a_lower_line_of_one_cell_into_the_top_of_the_next_is_banded_by_line() {
    let mut editor = editor_for(UNEVEN, true);
    let left = UNEVEN.find("one").unwrap();
    put_caret(&mut editor, left);
    let (second, _) = press(&mut editor, true);
    let right = UNEVEN.find("alpha").unwrap();
    put_caret(&mut editor, right);
    let right_x = caret_rect(&mut editor)[0];
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(second),
        ByteOffset::new(right + 5),
    ));

    let mut bands = tints(&mut editor);
    bands.sort_by(|a, b| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    let top = bands[0];
    assert!(
        top[0] >= right_x - 0.01,
        "the first line holds only the right cell's text: {top:?} against {right_x}"
    );
    assert!(bands.len() >= 3, "the rest of the left cell: {bands:?}");
    for lower in &bands[1..] {
        assert!(
            lower[0] + lower[2] <= right_x,
            "a lower line is the left cell's alone: {lower:?}"
        );
    }
    assert!(
        bands.windows(2).all(|pair| pair[1][1] > pair[0][1]),
        "one band per line, none repeated: {bands:?}"
    );
}

/// A selection over two table rows tints each row's lines, and the tints tile without overlap.
#[test]
fn a_selection_spanning_two_table_rows_tiles_them() {
    let mut editor = editor_for(BELOW, true);
    let (_, ys) = extent(&mut editor);
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(0),
        ByteOffset::new(BELOW.rfind("omega").unwrap() + 3),
    ));
    let mut bands = tints(&mut editor);
    bands.sort_by(|a, b| a[1].total_cmp(&b[1]));
    let in_long_row: Vec<_> = bands
        .iter()
        .filter(|band| band[1] >= ys[1] && band[1] < ys[2])
        .collect();
    assert!(in_long_row.len() > 2, "the wrapped row's lines: {bands:?}");
    assert!(
        (in_long_row[0][0] - origin().0).abs() < 0.01,
        "a row the selection began before is tinted from its left edge: {:?}",
        in_long_row[0]
    );
    for pair in bands.windows(2) {
        assert!(
            (pair[0][1] + pair[0][3] - pair[1][1]).abs() < 0.01,
            "the bands meet exactly: {pair:?}"
        );
    }
    let last = bands.last().unwrap();
    assert!(
        (last[1] - ys[2]).abs() < 0.01,
        "the next row starts where the long one ends"
    );
}

/// Only the pipes between two cells selected: there is no text to tint, and the row's height of
/// highlight on text nobody chose would be wrong.
#[test]
fn selecting_only_the_pipes_of_a_wrapped_row_tints_no_line() {
    let mut editor = editor_for(BELOW, true);
    let pipe = BELOW.find("| alpha").unwrap();
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(pipe),
        ByteOffset::new(pipe + 1),
    ));
    assert!(tints(&mut editor).is_empty());
}

/// **A selection that stops exactly at a row's end does not cover the line break**, so its last band
/// is no wider than the text; one byte more and it is six pixels wider.
#[test]
fn a_selection_ending_at_the_row_end_gets_no_line_break_width() {
    let mut editor = editor_for(BELOW, true);
    let notes = BELOW.find("alpha").unwrap();
    let cell_end = BELOW.find(" |\n| b").unwrap();
    let row_end = cell_end + 1;
    put_caret(&mut editor, cell_end);
    let end_x = caret_rect(&mut editor)[0];

    let last_right = |editor: &mut Editor<Grid>, to: usize| {
        editor.document_mut().set_selection(Selection::new(
            ByteOffset::new(notes + 6),
            ByteOffset::new(to),
        ));
        let mut bands = tints(editor);
        bands.sort_by(|a, b| a[1].total_cmp(&b[1]));
        let last = bands.last().copied().unwrap();
        last[0] + last[2]
    };
    assert!((last_right(&mut editor, row_end) - end_x).abs() < 0.01);
    assert!((last_right(&mut editor, row_end + 1) - (end_x + 6.0)).abs() < 0.01);
}

/// At twice the scale every band is twice the size, in every component.
#[test]
fn bands_are_scaled_with_the_display() {
    let mut editor = editor_for(BELOW, true);
    let notes = BELOW.find("alpha").unwrap();
    editor.document_mut().set_selection(Selection::new(
        ByteOffset::new(notes + 6),
        ByteOffset::new(BELOW.rfind("omega").unwrap()),
    ));
    let colour = Theme::default().selection;
    let rects = |editor: &mut Editor<Grid>, scale: f32| -> Vec<[f32; 4]> {
        editor.build_frame(NARROW * scale, HEIGHT * scale, scale);
        editor
            .build_frame(NARROW * scale, HEIGHT * scale, scale)
            .iter()
            .filter(|quad| quad.colour == [colour.r, colour.g, colour.b, colour.a])
            .map(|quad| quad.rect)
            .collect()
    };
    let one = rects(&mut editor, 1.0);
    let two = rects(&mut editor, 2.0);
    assert!(one.len() > 2);
    assert_eq!(one.len(), two.len());
    for (a, b) in one.iter().zip(&two) {
        for part in 0..4 {
            assert!(
                (a[part] * 2.0 - b[part]).abs() < 0.05,
                "component {part}: {a:?} against {b:?}"
            );
        }
    }
}
