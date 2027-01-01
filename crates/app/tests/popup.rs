//! The lists a toolbar button opens: heading levels, and whatever did not fit on the bar.
//!
//! Three claims carry MDEDIT-116:
//!
//! - **nothing is silently lost** — what the bar drops and what the overflow list offers are one
//!   partition of one set, and neither half may forget an action;
//! - a list is a **third z-order**, drawn after the floating bar and asked before it, and a row that
//!   cannot be clicked is the failure this ticket is most likely to ship;
//! - it closes the way every other panel does.
//!
//! The third z-order is not theoretical. The first build of this had `Editor::click` dismiss the
//! tooltip before hit-testing the menu, and dismissal closed the menu — so every click on a row fell
//! through to the document. It looked exactly like a menu that was not wired up.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use mdedit_app::editor::Editor;
use mdedit_app::popup;
use mdedit_app::toolbar::{self, Action};
use mdedit_document::Selection;
use mdedit_offsets::ByteOffset;

use crate::stub;
use stub::{Grid, MARGIN};

/// Wide enough for every button — see `toolbar.rs` for why the stub needs more than 900.
const WIDE: f32 = 1000.0;
/// Narrow enough that the bar has to drop something.
const NARROW: f32 = 420.0;
const HEIGHT: f32 = MARGIN + 400.0;

fn editor(text: &str, width: f32) -> Editor<Grid> {
    let mut editor = Editor::new(text, Grid::new());
    let _ = editor.build_frame(width, HEIGHT, 1.0);
    editor
}

fn caret_at(editor: &mut Editor<Grid>, offset: usize) {
    editor
        .document_mut()
        .set_selection(Selection::caret(ByteOffset::new(offset)));
}

/// The middle of a button on the bar.
fn centre_of(editor: &Editor<Grid>, action: Action) -> (f32, f32) {
    let button = editor
        .toolbar_buttons()
        .iter()
        .find(|button| button.action == action)
        .unwrap_or_else(|| panic!("{action:?} should be on the bar"));
    (button.x + button.width / 2.0, toolbar::HEIGHT / 2.0)
}

/// Opens a list by clicking the button that owns it.
fn open(editor: &mut Editor<Grid>, button: Action) {
    let (x, y) = centre_of(editor, button);
    editor.click(x, y);
    let _ = editor.build_frame(editor_width(editor), HEIGHT, 1.0);
}

/// The width the editor was last drawn at, so a helper can redraw without being told.
fn editor_width(editor: &Editor<Grid>) -> f32 {
    // The overflow button only exists on a narrow bar, so its presence is the discriminator.
    if editor
        .toolbar_buttons()
        .iter()
        .any(|button| button.action == Action::More)
    {
        NARROW
    } else {
        WIDE
    }
}

/// Where the middle of a row is, in window coordinates.
fn row_centre(editor: &Editor<Grid>, index: usize) -> (f32, f32) {
    let (x, y) = editor.menu_at().expect("a list should be open");
    (
        x + editor.menu_width().expect("a list should be open") / 2.0,
        y + popup::row_top(index) + popup::ROW_HEIGHT / 2.0,
    )
}

// ---- nothing is silently lost ----

/// **The property the ticket's title is about.** What the bar draws and what the overflow offers are
/// one partition of one set: every action appears in exactly one of them, in order.
///
/// Checked across a sweep of widths rather than at one, because the interesting cases are the ones
/// either side of a button's edge and picking a width by hand would miss them.
#[test]
fn every_button_is_either_drawn_or_in_the_overflow() {
    let all = [toolbar::STANDARD, toolbar::MARKDOWN].concat();
    let widths = vec![28.0_f32; all.len()];

    for step in (60..=1200).step_by(20) {
        let available = f32::from(u16::try_from(step).unwrap());
        let row = toolbar::overflowing(&all, &widths, available);
        let drawn: Vec<Action> = row
            .buttons
            .iter()
            .map(|button| button.action)
            .filter(|action| *action != Action::More)
            .collect();

        let rejoined: Vec<Action> = drawn.iter().copied().chain(row.dropped.clone()).collect();
        assert_eq!(
            rejoined, all,
            "at {available}px the two halves do not rejoin into the whole set"
        );
    }
}

/// A wide bar has no overflow button and reserves no room for one — a window with space for
/// everything must not be one button short for the sake of a control that never appears.
#[test]
fn a_wide_bar_has_no_overflow_button() {
    let all = [toolbar::STANDARD, toolbar::MARKDOWN].concat();
    let widths = vec![28.0_f32; all.len()];

    let row = toolbar::overflowing(&all, &widths, 5000.0);
    assert!(row.dropped.is_empty());
    assert!(
        !row.buttons.iter().any(|b| b.action == Action::More),
        "nothing was dropped, so there is nothing to open"
    );
    assert_eq!(row.buttons.len(), all.len());
}

/// A narrow one ends with it, and the button is the last thing on the row rather than somewhere in
/// the middle of what fitted.
#[test]
fn a_narrow_bar_ends_with_the_overflow_button() {
    let all = [toolbar::STANDARD, toolbar::MARKDOWN].concat();
    let widths = vec![28.0_f32; all.len()];

    let row = toolbar::overflowing(&all, &widths, 300.0);
    assert!(!row.dropped.is_empty(), "300px cannot hold all of them");
    assert_eq!(
        row.buttons.last().map(|b| b.action),
        Some(Action::More),
        "the overflow button belongs at the end"
    );
    assert!(
        row.buttons
            .iter()
            .rev()
            .skip(1)
            .all(|b| b.action != Action::More),
        "and only once"
    );
}

/// The reserve is not double-counted: the row including its overflow button still fits.
#[test]
fn the_row_with_its_overflow_button_still_fits() {
    let all = [toolbar::STANDARD, toolbar::MARKDOWN].concat();
    let widths = vec![28.0_f32; all.len()];

    for step in (80..=900).step_by(10) {
        let available = f32::from(u16::try_from(step).unwrap());
        let row = toolbar::overflowing(&all, &widths, available);
        if let Some(last) = row.buttons.last() {
            assert!(
                last.right() <= available,
                "at {available}px the row runs to {} — the reserve was not enough",
                last.right()
            );
        }
    }
}

// ---- the heading list ----

#[test]
fn the_bar_has_one_heading_button_not_three() {
    let editor = editor("prose\n", WIDE);
    let headings: Vec<Action> = editor
        .toolbar_buttons()
        .iter()
        .map(|button| button.action)
        .filter(|action| matches!(action, Action::Heading(_) | Action::Headings))
        .collect();

    assert_eq!(headings, vec![Action::Headings]);
}

/// Six levels, where the bar only ever had room for three. H4 to H6 stop being chord-only, which is
/// what collapsing the buttons bought.
#[test]
fn the_heading_list_offers_all_six_levels() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);

    assert_eq!(editor.menu_rows(), Some(toolbar::HEADINGS));
}

#[test]
fn choosing_a_level_applies_it_and_closes() {
    let mut editor = editor("prose\n", WIDE);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Headings);

    // Row four is Heading(5), which no chord on the bar could reach before this ticket.
    let (x, y) = row_centre(&editor, 4);
    editor.click(x, y);

    assert_eq!(editor.document().to_string(), "##### prose\n");
    assert_eq!(editor.menu_rows(), None, "and it closed behind itself");
}

/// Clicking the button that opened a list closes it, which is what every menu does.
#[test]
fn the_button_that_opened_it_closes_it() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);
    assert!(editor.menu_rows().is_some());

    open(&mut editor, Action::Headings);
    assert_eq!(editor.menu_rows(), None);
}

// ---- the list of lists (MDEDIT-144) ----

/// The index of `action` in the open list.
fn row_of(editor: &Editor<Grid>, action: Action) -> usize {
    editor
        .menu_rows()
        .expect("a list should be open")
        .iter()
        .position(|row| *row == action)
        .unwrap_or_else(|| panic!("{action:?} should be a row"))
}

#[test]
fn the_lists_button_offers_bullet_and_numbered() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Lists);
    assert_eq!(editor.menu_kind(), Some(toolbar::Menu::Lists));
    assert_eq!(editor.menu_rows(), Some(toolbar::LISTS));
    // Words beside the icons, because a bullet and a number are pictures that want a name.
    assert!(popup::any_text(toolbar::LISTS));
}

#[test]
fn choosing_a_kind_applies_it_in_one_undo_step_and_closes() {
    let mut editor = editor("prose\n", WIDE);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Lists);
    let (x, y) = row_centre(&editor, row_of(&editor, Action::Ordered));
    editor.click(x, y);

    assert_eq!(editor.document().to_string(), "1. prose\n");
    assert_eq!(editor.menu_rows(), None, "and it closed behind itself");
    assert!(editor.document_mut().undo());
    assert_eq!(editor.document().to_string(), "prose\n");
}

/// The acceptance criterion the ticket turned on: switching kind from the list keeps a task's box
/// and its tick, byte for byte.
#[test]
fn switching_kind_from_the_list_keeps_the_box() {
    let mut editor = editor("- [X] done\n", WIDE);
    caret_at(&mut editor, 8);
    open(&mut editor, Action::Lists);
    let (x, y) = row_centre(&editor, row_of(&editor, Action::Ordered));
    editor.click(x, y);
    assert_eq!(editor.document().to_string(), "1. [X] done\n");
}

/// The kind the line already is, chosen again, removes the list — box and all — as choosing your
/// own heading level clears it.
#[test]
fn choosing_the_lines_own_kind_removes_the_list() {
    let mut editor = editor("1. [ ] step\n", WIDE);
    caret_at(&mut editor, 8);
    open(&mut editor, Action::Lists);
    assert!(editor.is_lit(Action::Ordered), "its own kind's row is lit");
    assert!(!editor.is_lit(Action::Bullet));
    let (x, y) = row_centre(&editor, row_of(&editor, Action::Ordered));
    editor.click(x, y);
    assert_eq!(editor.document().to_string(), "step\n");
}

#[test]
fn the_lists_button_closes_its_own_list() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Lists);
    assert!(editor.menu_rows().is_some());
    open(&mut editor, Action::Lists);
    assert_eq!(editor.menu_rows(), None);
}

// ---- the overflow list ----

#[test]
fn the_overflow_list_holds_exactly_what_the_bar_dropped() {
    let mut editor = editor("prose\n", NARROW);
    let drawn: Vec<Action> = editor
        .toolbar_buttons()
        .iter()
        .map(|button| button.action)
        .filter(|action| *action != Action::More)
        .collect();
    assert!(
        editor
            .toolbar_buttons()
            .iter()
            .any(|b| b.action == Action::More),
        "{NARROW}px should not hold every button"
    );

    open(&mut editor, Action::More);
    let rows = editor
        .menu_rows()
        .expect("the list should be open")
        .to_vec();

    let rejoined: Vec<Action> = drawn.iter().copied().chain(rows).collect();
    assert_eq!(
        rejoined,
        [toolbar::STANDARD, toolbar::MARKDOWN].concat(),
        "the bar and its overflow should rejoin into the whole set"
    );
}

#[test]
fn choosing_from_the_overflow_performs_it() {
    let mut editor = editor("some prose\n", NARROW);
    editor
        .document_mut()
        .set_selection(Selection::new(ByteOffset::new(0), ByteOffset::new(10)));
    open(&mut editor, Action::More);

    let rows = editor.menu_rows().expect("open").to_vec();
    let index = rows
        .iter()
        .position(|action| *action == Action::Link)
        .expect("Link is far enough right to be displaced at this width");

    let before = editor.document().to_string();
    let (x, y) = row_centre(&editor, index);
    editor.click(x, y);

    // **Link's effect is a dialog since MDEDIT-129**, not an edit. That is still the row performing
    // its action — what this test is about is that a row reached through the overflow does exactly
    // what the button would have done, and the button opens a dialog too.
    assert!(
        editor.dialog().is_some(),
        "Link should have run, and running it opens the dialog"
    );
    assert_eq!(
        editor.document().to_string(),
        before,
        "and a dialog writes nothing until it is accepted"
    );
    assert_eq!(editor.menu_rows(), None, "the overflow closed behind it");

    // The whole way through, so the row is not merely opening something that cannot finish.
    assert!(editor.accept_dialog() || editor.dialog().is_some());
}

/// Widening the window while the overflow list is open closes it. Leaving it would offer actions
/// that are back on the bar, and re-pointing it at nothing would leave an empty panel.
#[test]
fn widening_the_window_closes_the_overflow_list() {
    let mut editor = editor("prose\n", NARROW);
    open(&mut editor, Action::More);
    assert!(editor.menu_rows().is_some());

    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    assert_eq!(editor.menu_rows(), None);
}

/// The heading list is *not* about the window, so widening leaves it alone.
#[test]
fn widening_the_window_leaves_the_heading_list_alone() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);

    let _ = editor.build_frame(WIDE + 200.0, HEIGHT, 1.0);
    assert!(editor.menu_rows().is_some());
}

// ---- the z-order, which is where this breaks ----

/// **The bug this shipped with once.** `Editor::click` dismissed the tooltip before hit-testing the
/// menu, and dismissal closed the menu — so a click on a row found nothing open and fell through to
/// the document. It looked exactly like a menu that had never been wired up.
#[test]
fn a_click_on_a_row_reaches_the_row_and_not_the_document() {
    let source = "some prose here\nand a second line\n";
    let mut with = editor(source, WIDE);
    caret_at(&mut with, 2);
    open(&mut with, Action::Headings);

    // The same click, on an editor with no list open, lands in the text — which is what makes this
    // a test about the z-order rather than about the coordinates.
    let (x, y) = row_centre(&with, 0);
    let mut without = editor(source, WIDE);
    caret_at(&mut without, 2);
    without.click(x, y);
    let landed = without.document().selection();

    assert!(with.click(x, y), "the list should swallow the click");
    assert_eq!(
        with.document().to_string(),
        "# some prose here\nand a second line\n",
        "the row acted"
    );
    assert_ne!(
        with.document().selection(),
        landed,
        "the click reached the document underneath instead of the row"
    );
}

/// A click off the panel closes it and is swallowed. A click that both dismissed and landed is how
/// somebody closing a menu accidentally moves their caret.
#[test]
fn a_click_outside_the_list_closes_it_and_is_swallowed() {
    let mut editor = editor("some prose here\nand a second line\n", WIDE);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Headings);

    let before = editor.document().selection();
    let deep = editor.content_rect().top_edge() + 40.0;
    assert!(editor.click(300.0, deep), "the list should swallow it");

    assert_eq!(editor.menu_rows(), None, "and close");
    assert_eq!(
        editor.document().selection(),
        before,
        "the caret must not move on the click that dismissed the menu"
    );
}

// ---- how it closes ----

#[test]
fn typing_closes_it() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);
    editor.insert_text("x");
    assert_eq!(editor.menu_rows(), None);
}

/// **A click on a tab closes the list and does not switch tab**, which is the same rule as clicking
/// anywhere else while one is open: the first click belongs to the menu. The second one switches.
///
/// Worth its own test rather than folding into the general dismissal case, because a tab is chrome
/// and the temptation is to let chrome through — which would mean closing a menu could also change
/// the document under it.
#[test]
fn a_click_on_a_tab_closes_the_list_before_it_switches() {
    let dir = tempfile::TempDir::new().unwrap();
    let first = dir.path().join("first.md");
    let second = dir.path().join("second.md");
    std::fs::write(&first, "one\n").unwrap();
    std::fs::write(&second, "two\n").unwrap();

    let mut workspace = mdedit_session::Workspace::new();
    workspace.add(first);
    workspace.add(second);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.show_tab(1);
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    open(&mut editor, Action::Headings);

    let tab = editor.tab_rects()[0];
    let at = (tab.x + 5.0, toolbar::HEIGHT + 5.0);
    editor.click(at.0, at.1);
    assert_eq!(editor.menu_rows(), None, "the list closed");
    assert_eq!(editor.workspace().active(), Some(1), "and nothing switched");

    editor.click(at.0, at.1);
    assert_eq!(
        editor.workspace().active(),
        Some(0),
        "the second one switches"
    );
}

// ---- hover ----

/// A menu highlights the row under the pointer **at once**. No dwell: the highlight is the feedback
/// that the row is a target at all, where a tooltip is extra information about a button already
/// visible.
#[test]
fn a_row_lights_under_the_pointer() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);
    assert_eq!(editor.hovered_row(), None, "nothing hovered yet");

    let (x, y) = row_centre(&editor, 3);
    assert!(editor.hover(x, y), "moving onto a row is a redraw");
    assert_eq!(editor.hovered_row(), Some(3));

    let (x, y) = row_centre(&editor, 1);
    editor.hover(x, y);
    assert_eq!(editor.hovered_row(), Some(1));
}

/// Off the panel, nothing is hovered — including over the bar behind it, because the list is above
/// everything while it is open.
#[test]
fn moving_off_the_list_lights_nothing() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);
    let (x, y) = row_centre(&editor, 2);
    editor.hover(x, y);
    assert_eq!(editor.hovered_row(), Some(2));

    // Well below the panel, which is taller than it looks: six rows plus its margins reach a good
    // way into the document. The first version of this test used the content rect's top edge and
    // was still inside the list.
    let below = y + popup::height_of(6) + 40.0;
    editor.hover(x, below);
    assert_eq!(editor.hovered_row(), None);
    assert_eq!(editor.tooltip(), None, "and no tooltip was raised either");
}

/// Closing the list forgets which row was under the pointer, or the next one to open would come up
/// with a row already lit.
#[test]
fn closing_the_list_forgets_the_hovered_row() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Headings);
    let (x, y) = row_centre(&editor, 2);
    editor.hover(x, y);

    editor.insert_text("x");
    assert_eq!(editor.hovered_row(), None);
}

// ---- geometry, on its own ----

#[test]
fn a_list_at_the_right_edge_stays_inside_the_window() {
    let width = popup::width_of(120.0);
    let (x, _) = popup::place(width, 380.0, toolbar::HEIGHT, 400.0);

    assert!(x >= 0.0);
    assert!(
        x + width <= 400.0,
        "a panel from {x} for {width} runs past 400"
    );
}

#[test]
fn a_window_narrower_than_the_list_keeps_its_left_edge() {
    let (x, _) = popup::place(300.0, 40.0, toolbar::HEIGHT, 80.0);
    assert_eq!(x, 0.0);
}

#[test]
fn a_list_hangs_below_the_bar() {
    let (_, y) = popup::place(100.0, 50.0, toolbar::HEIGHT, 900.0);
    assert!(y >= toolbar::HEIGHT);
}

/// Row boundaries are exclusive at the bottom, so two neighbouring rows cannot both claim a pixel.
#[test]
fn hit_testing_is_exclusive_at_a_row_boundary() {
    let at = (10.0, 50.0);
    let width = 120.0;
    let first_row_ends = 50.0 + popup::MARGIN + popup::ROW_HEIGHT;

    assert_eq!(
        popup::hit_test(3, 40.0, first_row_ends - 0.5, at, width),
        Some(0)
    );
    assert_eq!(popup::hit_test(3, 40.0, first_row_ends, at, width), Some(1));
}

/// The margins are part of the panel — a click in them hits no row, and the caller still swallows
/// it, because a click on a menu is never a click on what is behind the menu.
#[test]
fn the_margin_is_on_the_panel_but_on_no_row() {
    let at = (10.0, 50.0);
    let width = 120.0;

    assert_eq!(popup::hit_test(3, 40.0, 51.0, at, width), None);
    assert!(popup::contains(3, 40.0, 51.0, at, width));
    assert!(
        !popup::contains(3, 40.0, 49.0, at, width),
        "above the panel"
    );
}

/// A heading list carries no words, so it is the icon column and no more. Six lines of "Heading 3"
/// beside an `H3` says it twice, the second time in smaller type.
#[test]
fn a_heading_row_has_no_words_and_every_other_row_does() {
    assert_eq!(popup::text_for(Action::Heading(2)), None);
    assert_eq!(popup::text_for(Action::Link), Some("Link".to_owned()));
    assert!(!popup::any_text(toolbar::HEADINGS));
    assert!(popup::any_text(&[Action::Link, Action::Heading(1)]));
}

// ---- the size picker (MDEDIT-127) ----

/// Where the middle of a picker cell is, in window coordinates.
fn cell_centre(editor: &Editor<Grid>, row: usize, column: usize) -> (f32, f32) {
    let (x, y) = editor.menu_at().expect("the picker should be open");
    let (cell_x, cell_y) = popup::grid::cell_at(row, column);
    (
        x + cell_x + popup::grid::CELL / 2.0,
        y + cell_y + popup::grid::CELL / 2.0,
    )
}

/// **MDEDIT-87 shipped this button writing a fixed 2×2 skeleton and it was rejected on sight.** The
/// button is back because it no longer writes anything on its own — it opens a panel that is not a
/// list, which is the one thing this bar had never had.
#[test]
fn the_table_button_opens_a_picker_rather_than_writing_a_table() {
    let mut editor = editor("prose\n", WIDE);
    let before = editor.document().to_string();
    open(&mut editor, Action::Table);

    assert_eq!(editor.menu_kind(), Some(toolbar::Menu::TableSize));
    assert_eq!(
        editor.document().to_string(),
        before,
        "opening the picker must not write anything"
    );
    assert_eq!(
        editor.menu_rows(),
        Some(&[][..]),
        "a grid has no rows of actions"
    );
}

/// The gesture: the pointer sizes the table, the click inserts it.
#[test]
fn choosing_a_cell_inserts_that_size_and_closes() {
    let mut editor = editor("prose\n", WIDE);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Table);

    // Row 2, column 3 — zero-based, so three rows by four columns.
    let (x, y) = cell_centre(&editor, 2, 3);
    assert!(editor.click(x, y), "the picker should swallow the click");

    let text = editor.document().to_string();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "prose");
    assert_eq!(lines[1], "", "the blank line GFM needs above a table");
    assert_eq!(lines[3], "| --- | --- | --- | --- |");
    assert_eq!(lines.len(), 6, "prose, a blank line, and four table rows");
    assert_eq!(editor.menu_kind(), None, "and it closed behind itself");
}

/// The top-left cell is a table, not a nothing. A picker whose smallest offer is two rows is one
/// that lies about its own first square.
#[test]
fn the_top_left_cell_is_a_one_by_one_table() {
    let mut editor = editor("", WIDE);
    open(&mut editor, Action::Table);

    let (x, y) = cell_centre(&editor, 0, 0);
    editor.click(x, y);

    assert_eq!(editor.document().to_string(), "|     |\n| --- |\n");
}

/// Hover-to-size, with no dwell — the lit block *is* the table, so its shape is read rather than
/// counted.
#[test]
fn a_cell_lights_under_the_pointer() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Table);
    assert_eq!(editor.hovered_cell(), None, "nothing hovered yet");

    let (x, y) = cell_centre(&editor, 3, 5);
    assert!(editor.hover(x, y), "moving onto a cell is a redraw");
    assert_eq!(editor.hovered_cell(), Some((3, 5)));

    let (x, y) = cell_centre(&editor, 0, 1);
    editor.hover(x, y);
    assert_eq!(editor.hovered_cell(), Some((0, 1)));
    assert_eq!(editor.hovered_row(), None, "a grid lights no rows");
}

/// Closing the picker forgets the cell, or the next one to open would come up already sized.
#[test]
fn closing_the_picker_forgets_the_hovered_cell() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Table);
    let (x, y) = cell_centre(&editor, 2, 2);
    editor.hover(x, y);
    assert_eq!(editor.hovered_cell(), Some((2, 2)));

    editor.insert_text("x");
    assert_eq!(editor.hovered_cell(), None);
    assert_eq!(editor.menu_kind(), None);
}

/// **Where MDEDIT-116's row version had its one bug**, now with two axes to get wrong. Boundaries
/// are exclusive at the far edge, so two neighbouring cells cannot both claim a pixel.
#[test]
fn hit_testing_is_exclusive_at_a_cell_boundary() {
    let at = (10.0, 50.0);
    let first_column_ends = 10.0 + popup::MARGIN + popup::grid::PITCH;
    let first_row_ends = 50.0 + popup::MARGIN + popup::grid::PITCH;

    assert_eq!(
        popup::grid::hit_test(first_column_ends - 0.5, first_row_ends - 0.5, at),
        Some((0, 0))
    );
    assert_eq!(
        popup::grid::hit_test(first_column_ends, first_row_ends - 0.5, at),
        Some((0, 1))
    );
    assert_eq!(
        popup::grid::hit_test(first_column_ends - 0.5, first_row_ends, at),
        Some((1, 0))
    );
}

/// **No dead pixels between two squares.** The gap is drawn, not hit-tested: a cell owns its whole
/// pitch. A pointer crossing the grid must never find itself over nothing.
#[test]
fn the_gap_between_two_cells_belongs_to_a_cell() {
    let at = (10.0, 50.0);
    let (cell_x, cell_y) = popup::grid::cell_at(0, 0);
    // Just past the drawn square's right edge, which is where the gap is.
    let in_the_gap = 10.0 + cell_x + popup::grid::CELL + 0.5;

    assert_eq!(
        popup::grid::hit_test(in_the_gap, 50.0 + cell_y + 1.0, at),
        Some((0, 0)),
        "the gap after a square is still that square's"
    );
}

/// The claim above at **every** cell rather than at the one that happened to be interesting: across
/// a cell's whole pitch, gap included, the answer is that cell and no other.
///
/// The last fraction is the one that matters. At 0.9 of the pitch the pointer is past the drawn
/// square and in the gap after it, which is the point in the grid a naive hit test loses.
#[test]
fn every_part_of_every_cell_answers_with_that_cell() {
    let at = (10.0, 50.0);

    for row in 0..popup::grid::ROWS {
        for column in 0..popup::grid::COLUMNS {
            let (cell_x, cell_y) = popup::grid::cell_at(row, column);
            for fraction in [0.0_f32, 0.25, 0.5, 0.9] {
                let (x, y) = (
                    at.0 + cell_x + popup::grid::PITCH * fraction,
                    at.1 + cell_y + popup::grid::PITCH * fraction,
                );
                assert_eq!(
                    popup::grid::hit_test(x, y, at),
                    Some((row, column)),
                    "{fraction} of the way into cell ({row}, {column}), at ({x}, {y})"
                );
            }
        }
    }
}

/// The margins and the caption strip are on the panel and on no cell. A click there hits nothing and
/// is still swallowed, for the reason the row version gives.
#[test]
fn the_margin_and_the_caption_are_on_the_picker_but_on_no_cell() {
    let at = (10.0, 50.0);

    assert_eq!(popup::grid::hit_test(11.0, 60.0, at), None, "left margin");
    assert_eq!(popup::grid::hit_test(40.0, 51.0, at), None, "top margin");
    let caption = 50.0 + popup::grid::caption_middle();
    assert_eq!(popup::grid::hit_test(40.0, caption, at), None, "caption");

    assert!(popup::grid::contains(11.0, 60.0, at));
    assert!(popup::grid::contains(40.0, caption, at));
    assert!(!popup::grid::contains(40.0, 49.0, at), "above the panel");
    assert!(
        !popup::grid::contains(40.0, 50.0 + popup::grid::height(), at),
        "below it"
    );
}

/// The caption strip sits between the grid and the bottom margin, so it is not
/// `height() - CAPTION / 2` — that lands in the margin, and the words would sit low in the panel.
#[test]
fn the_caption_sits_below_the_grid_and_above_the_bottom_margin() {
    let last_row = popup::grid::cell_at(popup::grid::ROWS - 1, 0).1 + popup::grid::PITCH;
    let middle = popup::grid::caption_middle();

    assert!(middle > last_row, "the caption overlaps the last row");
    assert!(
        middle < popup::grid::height() - popup::MARGIN,
        "the caption is in the bottom margin"
    );
}

/// **`rows` counts the header**, so the caption describes the squares that are lit rather than the
/// body rows underneath them.
#[test]
fn the_caption_names_the_lit_block() {
    assert_eq!(popup::grid::caption(3, 4), "3 × 4 table");
    assert_eq!(popup::grid::caption(1, 1), "1 × 1 table");
}

#[test]
fn the_picker_at_the_right_edge_stays_inside_the_window() {
    let width = popup::grid::width();
    let (x, _) = popup::place(width, 380.0, toolbar::HEIGHT, 400.0);

    assert!(x >= 0.0);
    assert!(
        x + width <= 400.0,
        "a picker from {x} for {width} runs past 400"
    );
}

// ---- a dropdown in the overflow list (MDEDIT-193) ----

/// Narrow enough that every button which opens a panel is displaced into the overflow list.
const NARROWEST: f32 = 300.0;

/// Opens the overflow list at [`NARROWEST`] and chooses `action` from it.
///
/// Panics if `action` was not displaced, rather than passing vacuously: a test about choosing a row
/// that is not there would say nothing at all.
fn choose_from_overflow(editor: &mut Editor<Grid>, action: Action) -> bool {
    let (x, y) = centre_of(editor, Action::More);
    editor.click(x, y);
    let _ = editor.build_frame(NARROWEST, HEIGHT, 1.0);
    let rows = editor
        .menu_rows()
        .expect("the overflow list should be open")
        .to_vec();
    let index = rows
        .iter()
        .position(|row| *row == action)
        .unwrap_or_else(|| panic!("{action:?} should be displaced at {NARROWEST}px: {rows:?}"));
    let (x, y) = row_centre(editor, index);
    let acted = editor.click(x, y);
    let _ = editor.build_frame(NARROWEST, HEIGHT, 1.0);
    acted
}

/// **The defect.** Every button that opens a panel opens it from the overflow list too, instead of
/// closing the list on a click that did nothing.
///
/// Driven by `Action::opens`, not by a list kept here, so the next button that opens a panel is
/// tested the day it is added — which is the shape the defect had: a third kind of row nobody had
/// thought to try from `More`.
#[test]
fn every_button_that_opens_a_panel_opens_it_from_the_overflow() {
    let openers: Vec<Action> = [toolbar::STANDARD, toolbar::MARKDOWN]
        .concat()
        .into_iter()
        .filter(|action| action.opens().is_some())
        .collect();
    assert!(
        openers.len() >= 2,
        "Headings and Table at least: {openers:?}"
    );

    for action in openers {
        let mut editor = editor("some prose\n", NARROWEST);
        assert!(choose_from_overflow(&mut editor, action), "{action:?}");
        assert_eq!(
            editor.menu_kind(),
            action.opens(),
            "{action:?} chosen from the overflow should open its own panel"
        );
    }
}

/// And what it opens works: a level chosen from the heading list reached that way applies.
#[test]
fn a_heading_level_chosen_after_the_overflow_applies() {
    let mut editor = editor("some prose\n", NARROWEST);
    choose_from_overflow(&mut editor, Action::Headings);
    let rows = editor
        .menu_rows()
        .expect("the heading list should be open")
        .to_vec();
    let index = rows
        .iter()
        .position(|row| *row == Action::Heading(2))
        .expect("the list offers H2");

    let (x, y) = row_centre(&editor, index);
    editor.click(x, y);

    assert_eq!(editor.document().to_string(), "## some prose\n");
    assert_eq!(editor.menu_kind(), None, "choosing a level closes the list");
}

/// Asked the way the bar asks, so inside a table Table opens the edit list rather than the size
/// picker — `menu_for`'s rule, which a lookup of `Action::opens` alone would have lost.
#[test]
fn table_from_the_overflow_inside_a_table_opens_the_edit_list() {
    let mut editor = editor("| a | b |\n| --- | --- |\n| 1 | 2 |\n", NARROWEST);
    caret_at(&mut editor, 2);
    let _ = editor.build_frame(NARROWEST, HEIGHT, 1.0);

    choose_from_overflow(&mut editor, Action::Table);

    assert_eq!(editor.menu_kind(), Some(toolbar::Menu::TableEdit));
}

/// One panel at a time: the overflow list is replaced, not stacked under, and the new one hangs
/// from the same place.
#[test]
fn the_opened_panel_replaces_the_overflow_list_where_it_was() {
    let mut editor = editor("some prose\n", NARROWEST);
    let (x, y) = centre_of(&editor, Action::More);
    editor.click(x, y);
    let overflow_top = editor.menu_at().expect("open").1;
    editor.click(x, y);
    assert_eq!(editor.menu_kind(), None, "a second click on More closes it");

    choose_from_overflow(&mut editor, Action::Headings);

    assert_eq!(editor.menu_kind(), Some(toolbar::Menu::Headings));
    assert_eq!(editor.menu_at().expect("open").1, overflow_top);
}

// ---- the icon column (MDEDIT-191) ----

/// **Each row's icon is drawn in the icon family, so the icon font is what answers it.** With the
/// font present every row puts one glyph in the icon column. A row that laid its icon out in the UI
/// face would get `.notdef`, which is dropped, and its column would be empty.
#[test]
fn with_the_icon_font_each_list_row_draws_its_icon() {
    let mut editor = Editor::new("prose\n", Grid::with_icon_font());
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Lists);
    let quads = editor.build_frame(WIDE, HEIGHT, 1.0);
    let (x, y) = editor.menu_at().expect("the list is open");

    for index in 0..toolbar::LISTS.len() {
        let top = y + popup::row_top(index);
        let glyphs_in_icon_column = quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= x
                    && quad.rect[0] < x + popup::ICON_COLUMN
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + popup::ROW_HEIGHT
            })
            .count();
        assert_eq!(
            glyphs_in_icon_column, 1,
            "row {index} should hold one icon glyph"
        );
    }
}

// ---- what a list draws, at a scale that is not one ----

fn dark_list(
    scale: f32,
    button: Action,
    rows: usize,
) -> (
    Vec<mdedit_app::gpu::QuadInstance>,
    mdedit_app::gpu::QuadInstance,
) {
    let mut editor = Editor::new("prose\n", Grid::new());
    editor.with_config(mdedit_app::config::Config {
        theme: mdedit_app::view::ThemeChoice::Dark,
        ..mdedit_app::config::Config::default()
    });
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    open(&mut editor, button);
    let quads = editor.build_frame(WIDE * scale, HEIGHT * scale, scale);

    let width = editor.menu_width().expect("a list should be open");
    let theme = mdedit_app::view::Theme::dark();
    let panel = quads
        .iter()
        .find(|quad| {
            quad.colour == [theme.panel.r, theme.panel.g, theme.panel.b, theme.panel.a]
                && quad.rect[2] == width * scale
                && quad.rect[3] == popup::height_of(rows) * scale
        })
        .copied()
        .expect("the list's panel is drawn");
    (quads, panel)
}

/// One logical pixel of hairline on every side, whatever the device scale: `height + 2` and
/// `height * 2` agree only for a panel two pixels tall.
#[test]
fn the_list_is_framed_one_pixel_proud_at_any_scale() {
    for scale in [1.0, 2.0] {
        let (quads, panel) = dark_list(scale, Action::Lists, 2);
        let line = mdedit_app::view::Theme::dark().line;
        stub::assert_halo(&quads, &panel, [line.r, line.g, line.b, line.a], scale);
    }
}

/// Every row says what it does, in the column after the icons. A row whose label was never laid out
/// is a row of icons with no names, and the stub's fixed-width glyphs make that countable.
#[test]
fn every_row_of_a_list_draws_its_name_from_the_text_column() {
    for scale in [1.0, 2.0] {
        let (quads, panel) = dark_list(scale, Action::Lists, 2);
        let text = mdedit_app::view::Theme::dark().text;
        let text = [text.r, text.g, text.b, text.a];

        for row in 0..2 {
            let top = panel.rect[1] + popup::row_top(row) * scale;
            let name: Vec<f32> = quads
                .iter()
                .filter(|quad| {
                    quad.colour == text
                        && quad.rect[0] >= panel.rect[0] + popup::ICON_COLUMN * scale
                        && quad.rect[1] >= top
                        && quad.rect[1] < top + popup::ROW_HEIGHT * scale
                })
                .map(|quad| quad.rect[0])
                .collect();

            assert!(!name.is_empty(), "row {row} has no name at scale {scale}");
            let first = name.iter().copied().fold(f32::MAX, f32::min);
            assert_eq!(
                first,
                panel.rect[0] + popup::ICON_COLUMN * scale,
                "row {row}'s name starts where the column does, at scale {scale}"
            );
        }
    }
}

/// A zoom throws away every laid-out label, the open list's among them. The list stays open, so its
/// next frame has to lay its row names out again rather than draw rows of icons with no words.
#[test]
fn a_list_still_names_its_rows_after_a_zoom() {
    let mut editor = editor("prose\n", WIDE);
    open(&mut editor, Action::Lists);
    editor.zoom_by(1);
    let quads = editor.build_frame(WIDE, HEIGHT, 1.0);
    let (x, y) = editor.menu_at().expect("a zoom leaves the list open");

    let names = quads
        .iter()
        .filter(|quad| {
            quad.rect[0] >= x + popup::ICON_COLUMN
                && quad.rect[1] >= y
                && quad.rect[1] < y + popup::height_of(2)
        })
        .count();
    assert!(names > 0, "the rows have no words after a zoom");
}

/// The grid's own edges: the margin's inner edge is the first cell's, and the caption strip and the
/// right margin, though on the panel, belong to no cell.
#[test]
fn the_picker_has_no_cell_in_its_caption_or_right_margin() {
    let at = (10.0, 50.0);
    let rows = f32::from(u8::try_from(popup::grid::ROWS).unwrap());
    let columns = f32::from(u8::try_from(popup::grid::COLUMNS).unwrap());
    let first = (at.0 + popup::MARGIN, at.1 + popup::MARGIN);

    assert_eq!(
        popup::grid::hit_test(first.0, first.1, at),
        Some((0, 0)),
        "the margin's inner edge is the first cell"
    );
    assert_eq!(
        popup::grid::hit_test(first.0 - 0.5, first.1, at),
        None,
        "left margin"
    );
    assert_eq!(
        popup::grid::hit_test(first.0, first.1 - 0.5, at),
        None,
        "top margin"
    );
    assert_eq!(
        popup::grid::hit_test(first.0, first.1 + rows * popup::grid::PITCH, at),
        None,
        "caption strip"
    );
    assert_eq!(
        popup::grid::hit_test(first.0 + columns * popup::grid::PITCH, first.1, at),
        None,
        "right margin"
    );
    assert_eq!(
        popup::grid::hit_test(
            first.0 + columns * popup::grid::PITCH - 0.5,
            first.1 + rows * popup::grid::PITCH - 0.5,
            at
        ),
        Some((popup::grid::ROWS - 1, popup::grid::COLUMNS - 1)),
        "the last cell"
    );
}

/// An icon is centred in its column: as much room before it as after. Left-aligned it would hug one
/// side, which is what the heading list did before it was fixed.
#[test]
fn a_rows_icon_is_centred_in_the_icon_column() {
    let mut editor = Editor::new("prose\n", Grid::with_icon_font());
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    caret_at(&mut editor, 2);
    open(&mut editor, Action::Lists);
    let quads = editor.build_frame(WIDE, HEIGHT, 1.0);
    let (x, y) = editor.menu_at().expect("the list is open");

    for index in 0..toolbar::LISTS.len() {
        let top = y + popup::row_top(index);
        let icon: Vec<[f32; 2]> = quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= x
                    && quad.rect[0] < x + popup::ICON_COLUMN
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + popup::ROW_HEIGHT
            })
            .map(|quad| [quad.rect[0], quad.rect[1]])
            .collect();
        assert_eq!(icon.len(), 1, "row {index}");

        let before = icon[0][0] - x;
        let after = (x + popup::ICON_COLUMN) - (icon[0][0] + stub::ADVANCE);
        assert_eq!(before, after, "row {index}'s icon is off-centre");

        // The stub's glyph sits a pixel above its baseline, and an icon's baseline is below the
        // row's middle, so that its ink is centred rather than hung from it.
        let baseline = icon[0][1] + 1.0;
        assert!(
            baseline > top + popup::ROW_HEIGHT / 2.0 && baseline < top + popup::ROW_HEIGHT,
            "row {index}'s icon baseline {baseline} is not in the lower half of its row"
        );

        // The row's words hang from the same middle: every glyph of them is in the lower half too.
        let words: Vec<f32> = quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= x + popup::ICON_COLUMN
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + popup::ROW_HEIGHT
            })
            .map(|quad| quad.rect[1] + 1.0)
            .collect();
        assert!(!words.is_empty(), "row {index} has words");
        assert!(
            words
                .iter()
                .all(|baseline| *baseline > top + popup::ROW_HEIGHT / 2.0),
            "row {index}'s words sit above the middle of their row: {words:?}"
        );
    }
}

/// A row closes the list, so the frame is always drawn again, whether or not the row changed the
/// document. Save and Copy do not, and the list stayed on screen after them (MDEDIT-259).
#[test]
fn every_row_of_the_overflow_list_redraws() {
    let mut narrow = editor("text", NARROWEST);
    let (x, y) = centre_of(&narrow, Action::More);
    narrow.click(x, y);
    let rows = narrow
        .menu_rows()
        .expect("the list should be open")
        .to_vec();
    assert!(
        rows.contains(&Action::Copy),
        "the row this is most about: {rows:?}"
    );

    for action in rows {
        let mut narrow = editor("text", NARROWEST);
        assert!(choose_from_overflow(&mut narrow, action), "{action:?}");
    }
}
