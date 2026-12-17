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
use mdedit_app::view::Theme;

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
