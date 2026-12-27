//! The file pane: its geometry, its hit-testing, and its own scrolling.
//!
//! The claim that matters most is the last one — that a click in the *text* still lands on the right
//! byte once the pane has moved the document's left edge. That is the failure `ContentRect` exists
//! to prevent, and the pane is the second feature to move that edge after the line-number gutter.
//!
//! The pane is also the first piece of chrome with internal state: a click at a given y means a
//! different row depending on how far the list is scrolled. So the offset is a parameter to both
//! `layout` and `hit_test` rather than something either remembers — they cannot disagree about where
//! a row is if neither of them knows.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use mdedit_app::clicks::SLOP;
use mdedit_app::content::Offset;
use mdedit_app::editor::Editor;
use mdedit_app::pane::{self, DEFAULT_WIDTH, HEADER_HEIGHT, Hit, ROW_HEIGHT};
use mdedit_app::pointer::Pointer;
use mdedit_app::view::Chrome;
use mdedit_session::Workspace;
use tempfile::TempDir;

use crate::stub;
use stub::{ADVANCE, Grid, LINE_HEIGHT, MARGIN};

const WIDTH: f32 = 700.0;
const HEIGHT: f32 = MARGIN + 400.0;

/// A workspace of `count` files, with the first showing.
fn editor_with_files(dir: &TempDir, count: usize, contents: &str) -> Editor<Grid> {
    editor_with_files_on(dir, count, contents, Grid::new())
}

/// The same, laid out by a given grid — for a test that needs the icon font present.
fn editor_with_files_on(dir: &TempDir, count: usize, contents: &str, grid: Grid) -> Editor<Grid> {
    let mut workspace = Workspace::new();
    for n in 0..count {
        let path = dir.path().join(format!("file-{n}.md"));
        std::fs::write(&path, contents).unwrap();
        workspace.add(path);
    }
    let mut editor = Editor::with_workspace(workspace, grid);
    editor.activate_saved_tab();
    editor
}

// ---------------------------------------------------------------------------
// Geometry, without a window.
// ---------------------------------------------------------------------------

#[test]
fn rows_stack_downwards_one_height_apart() {
    let rows = pane::layout(3, 400.0, 0.0, DEFAULT_WIDTH);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0].y, HEADER_HEIGHT,
        "the first row is below the header"
    );
    assert_eq!(rows[1].y, HEADER_HEIGHT + ROW_HEIGHT);
    assert_eq!(rows[2].y, HEADER_HEIGHT + ROW_HEIGHT * 2.0);
}

/// The same reason the strip stops at the edge: laying out forty labels to draw eight is the mistake
/// the renderer already avoids with document blocks.
#[test]
fn only_the_visible_rows_are_laid_out() {
    let rows = pane::layout(200, ROW_HEIGHT * 5.0, 0.0, DEFAULT_WIDTH);
    assert!(
        rows.len() <= 6,
        "a 200-file workspace should not lay out 200 rows to fill five: {}",
        rows.len()
    );
}

#[test]
fn scrolling_moves_which_rows_are_laid_out() {
    let unscrolled = pane::layout(50, ROW_HEIGHT * 4.0, 0.0, DEFAULT_WIDTH);
    let scrolled = pane::layout(50, ROW_HEIGHT * 4.0, ROW_HEIGHT * 10.0, DEFAULT_WIDTH);

    assert_eq!(unscrolled[0].index, 0);
    assert_eq!(scrolled[0].index, 10, "ten rows down");
    assert_eq!(
        scrolled[0].y, HEADER_HEIGHT,
        "and the tenth is now at the top of the list"
    );
}

/// A partly-scrolled list shows part of a row at the top, which is what makes scrolling look
/// continuous rather than jumping a row at a time.
#[test]
fn a_half_scrolled_row_still_lays_out() {
    let rows = pane::layout(50, ROW_HEIGHT * 4.0, ROW_HEIGHT * 2.5, DEFAULT_WIDTH);
    assert_eq!(rows[0].index, 2);
    assert_eq!(
        rows[0].y,
        HEADER_HEIGHT - ROW_HEIGHT / 2.0,
        "half of it is above the top of the list"
    );
}

#[test]
fn a_list_that_fits_cannot_scroll() {
    assert_eq!(pane::max_scroll(3, ROW_HEIGHT * 10.0), 0.0);
    assert!(pane::max_scroll(50, ROW_HEIGHT * 10.0) > 0.0);
}

// ---------------------------------------------------------------------------
// Hit-testing.
// ---------------------------------------------------------------------------

#[test]
fn a_click_selects_the_row_it_lands_in() {
    let rows = pane::layout(5, 400.0, 0.0, DEFAULT_WIDTH);
    assert_eq!(
        pane::hit_test(&rows, 20.0, HEADER_HEIGHT + 1.0),
        Some(Hit::Select(0))
    );
    assert_eq!(
        pane::hit_test(&rows, 20.0, HEADER_HEIGHT + ROW_HEIGHT + 1.0),
        Some(Hit::Select(1))
    );
}

/// The close region sits inside the row, so it has to be checked first or the body swallows it.
#[test]
fn a_click_on_the_close_region_closes() {
    let rows = pane::layout(5, 400.0, 0.0, DEFAULT_WIDTH);
    let (close_x, _) = rows[0].close_region();
    assert_eq!(
        pane::hit_test(&rows, close_x + 2.0, HEADER_HEIGHT + 1.0),
        Some(Hit::Close(0))
    );
}

#[test]
fn a_click_outside_the_pane_is_not_the_panes() {
    let rows = pane::layout(5, 400.0, 0.0, DEFAULT_WIDTH);
    assert_eq!(
        pane::hit_test(&rows, DEFAULT_WIDTH + 10.0, HEADER_HEIGHT + 1.0),
        None
    );
    assert_eq!(
        pane::hit_test(&rows, 20.0, ROW_HEIGHT * 50.0),
        None,
        "below the last row is nothing"
    );
}

/// The point of passing the offset to both: a click at a fixed y means a different file once the
/// list has moved under it.
#[test]
fn a_click_follows_the_scroll() {
    let unscrolled = pane::layout(50, 400.0, 0.0, DEFAULT_WIDTH);
    let scrolled = pane::layout(50, 400.0, ROW_HEIGHT * 10.0, DEFAULT_WIDTH);

    assert_eq!(
        pane::hit_test(&unscrolled, 20.0, HEADER_HEIGHT + 1.0),
        Some(Hit::Select(0))
    );
    assert_eq!(
        pane::hit_test(&scrolled, 20.0, HEADER_HEIGHT + 1.0),
        Some(Hit::Select(10))
    );
}

// ---------------------------------------------------------------------------
// Through the editor.
// ---------------------------------------------------------------------------

#[test]
fn the_two_presentations_are_exclusive() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");

    assert_eq!(editor.chrome(), Chrome::Strip, "the strip is the default");
    let strip_left = {
        let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
        editor.content_rect().left_edge()
    };

    editor.toggle_chrome();
    assert_eq!(editor.chrome(), Chrome::Pane);
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let pane_left = editor.content_rect().left_edge();

    assert!(
        pane_left > strip_left,
        "the pane takes horizontal space the strip did not: {strip_left} then {pane_left}"
    );
    assert_eq!(
        pane_left - strip_left,
        DEFAULT_WIDTH,
        "exactly the pane's width, and nothing else moved"
    );

    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(
        editor.content_rect().left_edge(),
        strip_left,
        "and back again"
    );
}

/// The document gets the room the other presentation is not using.
#[test]
fn the_document_is_taller_with_the_pane_than_with_the_strip() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");

    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let with_strip = editor.content_rect().height();

    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let with_pane = editor.content_rect().height();

    assert!(
        with_pane > with_strip,
        "the strip's height goes back to the document: {with_strip} then {with_pane}"
    );
}

/// The failure `ContentRect` exists to prevent, now that a second feature moves the left edge.
#[test]
fn a_click_in_the_text_lands_on_the_right_byte_with_the_pane_open() {
    let dir = TempDir::new().unwrap();
    let source = "hello world\n\nsecond line\n";

    let mut with_strip = editor_with_files(&dir, 1, source);
    let _ = with_strip.build_frame(WIDTH, HEIGHT, 1.0);
    let strip_left = with_strip.content_rect().left_edge();
    let strip_top = with_strip
        .content_rect()
        .to_window(0.0, 0.0, Offset::down(0.0))
        .1;
    with_strip.click_at(
        strip_left + 4.0 * ADVANCE,
        strip_top + LINE_HEIGHT * 2.0 + LINE_HEIGHT / 2.0,
    );
    let expected = with_strip.document().selection().head();

    let mut with_pane = editor_with_files(&dir, 1, source);
    with_pane.toggle_chrome();
    let _ = with_pane.build_frame(WIDTH, HEIGHT, 1.0);
    let pane_left = with_pane.content_rect().left_edge();
    let pane_top = with_pane
        .content_rect()
        .to_window(0.0, 0.0, Offset::down(0.0))
        .1;
    with_pane.click_at(
        pane_left + 4.0 * ADVANCE,
        pane_top + LINE_HEIGHT * 2.0 + LINE_HEIGHT / 2.0,
    );

    assert_eq!(
        with_pane.document().selection().head(),
        expected,
        "the same column of the same line is the same byte, whichever chrome is showing"
    );
}

#[test]
fn clicking_a_row_activates_that_file() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    assert_eq!(editor.workspace().active(), Some(0));
    editor.click(
        20.0,
        mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT + ROW_HEIGHT * 2.0 + 2.0,
    );
    assert_eq!(
        editor.workspace().active(),
        Some(2),
        "the third row shows the third file"
    );
}

#[test]
fn the_pane_scrolls_independently_of_the_document() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 60, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let document_before = editor.scroll_offset();
    assert!(editor.scroll_pane(ROW_HEIGHT * 5.0), "the list should move");
    assert_eq!(
        editor.scroll_offset(),
        document_before,
        "and the document should not"
    );

    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    // Two pixels into the pane's *first row*, which starts below the formatting bar rather than at
    // the top of the window.
    editor.click(20.0, mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT + 2.0);
    assert!(
        editor.workspace().active() != Some(0),
        "the top row is no longer the first file"
    );
}

#[test]
fn a_pane_with_few_files_does_not_scroll() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 2, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    assert!(
        !editor.scroll_pane(1000.0),
        "two rows fit, so there is nothing to scroll"
    );
}

#[test]
fn the_strip_does_not_scroll_as_a_pane() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 60, "# One\n\ntext\n");
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert!(
        !editor.scroll_pane(100.0),
        "the strip is showing; the pane has no offset to move"
    );
}

/// An empty workspace has nothing to list, so the pane takes no room — as the strip already does.
#[test]
fn an_empty_workspace_shows_no_pane() {
    let mut editor = Editor::new("# Scratch\n", Grid::new());
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(
        editor.content_rect().left_edge(),
        MARGIN,
        "no files, no pane"
    );
}

/// The trap the gutter and the status bar both hit: chrome is redrawn every frame, so anything it
/// lays out per frame is a text-engine call on the path a keystroke takes.
#[test]
fn a_still_frame_lays_out_no_pane_labels() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 40, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let after_first = editor.text_backend().layouts();

    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let since = editor.text_backend().layouts() - after_first;

    assert!(
        since <= 2,
        "a second frame of an unchanged 40-file pane should lay out the caret's chunk at most, \
         not {since}"
    );
}

/// The point of MDEDIT-60: the editor used to open on the strip every time, whatever you had
/// chosen. Toggling now records it, and a fresh editor reading the same file opens on it.
#[test]
fn the_chrome_choice_survives_a_restart() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("config.json");

    let mut editor = Editor::new("hello\n", Grid::new());
    editor.with_settings(mdedit_app::config::Settings::at(file.clone()));
    editor.toggle_chrome();
    assert_eq!(editor.chrome(), Chrome::Pane);
    // Written on the idle timer, not on the keystroke — which is why this has to be asked for.
    editor.on_idle();

    let mut next = Editor::new("hello\n", Grid::new());
    next.with_settings(mdedit_app::config::Settings::at(file));
    assert_eq!(
        next.chrome(),
        Chrome::Pane,
        "the next run should open on whichever was chosen"
    );
}

// ---------------------------------------------------------------------------
// The type icon (MDEDIT-174).
// ---------------------------------------------------------------------------

/// **Each of the seven languages gets an icon, and the grouping is the decision.** The icon font has
/// no JSON glyph and no YAML one, so the languages are grouped by what they are for: prose, structure,
/// and everything else. Asserted through the real `Language` values, so renaming one is caught here
/// rather than by a silently changed icon.
#[test]
fn every_language_has_an_icon() {
    use mdedit_app::file_icon::Icon;
    for (name, file, want) in [
        ("Markdown", "notes.md", Icon::Note),
        ("Markdown", "notes.markdown", Icon::Note),
        ("JSON", "config.json", Icon::Structured),
        ("YAML", "deploy.yaml", Icon::Structured),
        ("YAML", "deploy.yml", Icon::Structured),
        ("XML", "data.xml", Icon::Structured),
        ("TOML", "Cargo.toml", Icon::Structured),
        ("INI", "setup.ini", Icon::Structured),
        ("INI", "setup.cfg", Icon::Structured),
        ("Plain Text", "changelog.txt", Icon::Text),
        ("Plain Text", "unknown.zzz", Icon::Text),
        ("Plain Text", "no-extension", Icon::Text),
    ] {
        let language = mdedit_app::detect::language_for(std::path::Path::new(file));
        assert_eq!(language.name(), name, "{file} is not {name}");
        assert_eq!(Icon::of(language), want, "{file}");
    }
}

/// The three icons are three *different* glyphs. Two categories sharing one would be a column of
/// identical marks, which is the defect this feature exists to avoid — and the font's own
/// `Document`, `Page` and `MusicInfo` code points really are one glyph, so this is worth asserting.
#[test]
fn the_icons_are_told_apart() {
    use mdedit_app::file_icon::Icon;
    let glyphs = [Icon::Note, Icon::Structured, Icon::Text].map(Icon::glyph);
    assert_ne!(glyphs[0], glyphs[1]);
    assert_ne!(glyphs[1], glyphs[2]);
    assert_ne!(glyphs[0], glyphs[2]);

    let badges = [Icon::Note, Icon::Structured, Icon::Text].map(Icon::badge);
    assert_ne!(badges[0], badges[1]);
    assert_ne!(badges[1], badges[2]);
    assert_ne!(badges[0], badges[2]);
}

/// The name starts clear of the icon, and loses exactly the icon's column to it — which is what
/// MDEDIT-121's truncation then measures against.
#[test]
fn the_name_starts_after_the_icon() {
    let row = pane::layout(1, 400.0, 0.0, DEFAULT_WIDTH)[0];
    assert_eq!(row.label_x(), row.icon_x() + pane::ICON_WIDTH);
    assert_eq!(
        row.label_width(),
        DEFAULT_WIDTH - row.label_x() - (DEFAULT_WIDTH - row.close_region().0),
        "the name runs from past the icon to the close region",
    );
}

/// **A click on the icon selects the row**, as a click on its name does: the icon is part of the
/// row's body, not a control of its own.
#[test]
fn a_click_on_the_icon_selects_the_row() {
    let dir = TempDir::new().unwrap();
    let editor = editor_with_files(&dir, 3, "prose\n");
    let rows = pane::layout(3, 400.0, 0.0, DEFAULT_WIDTH);
    let second = rows[1];

    let at = second.icon_x() + pane::ICON_WIDTH / 2.0;
    assert_eq!(
        pane::hit_test(&rows, at, second.y + ROW_HEIGHT / 2.0),
        Some(Hit::Select(1)),
    );
    drop(editor);
}

/// **A machine whose fonts lack the icon draws a badge, not `.notdef`.** The grid stub answers
/// `.notdef` for every private-use code point on purpose (MDEDIT-92), so this is the fallback path,
/// and glyph quads in the icon's column are what says something was drawn there at all.
#[test]
fn a_missing_glyph_falls_back_to_something_visible() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 2, "prose\n");
    editor.toggle_chrome();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let row = pane::layout(2, 400.0, 0.0, DEFAULT_WIDTH)[0];
    let top = mdedit_app::toolbar::HEIGHT;
    let in_the_icon_column = |quad: &&mdedit_app::gpu::QuadInstance| {
        // A glyph, not one of the panel or row fills: those carry the whole-texture uv.
        quad.uv != [0.0, 0.0, 1.0, 1.0]
            && quad.rect[0] >= row.icon_x()
            && quad.rect[0] < row.label_x()
            && quad.rect[1] >= top + row.y
            && quad.rect[1] < top + row.bottom()
    };
    // **Counted, not merely present.** A `.notdef` box is one glyph and draws a quad of its own, so
    // "something is there" cannot tell tofu from a fallback. The badge's own letters can.
    let badge = mdedit_app::file_icon::Icon::Note.badge();
    assert_eq!(
        quads.iter().filter(in_the_icon_column).count(),
        badge.chars().count(),
        "the column should hold {badge:?}, not one box",
    );
}

/// **With the icon font present, the column holds the icon: one glyph, not the badge.** The other
/// half of the test above, and the half that says the row asked for the icon *family*. Every font
/// but the icon font answers a private-use code point with `.notdef`, so a row that laid its glyph
/// out in the UI face would fall back to its badge on the one machine that has the icon — which is
/// what `cargo-mutants` found nothing here could see.
#[test]
fn with_the_icon_font_the_column_holds_the_icon() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files_on(&dir, 2, "prose\n", Grid::with_icon_font());
    editor.toggle_chrome();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let row = pane::layout(2, 400.0, 0.0, DEFAULT_WIDTH)[0];
    let top = mdedit_app::toolbar::HEIGHT;
    let in_the_icon_column = |quad: &&mdedit_app::gpu::QuadInstance| {
        quad.uv != [0.0, 0.0, 1.0, 1.0]
            && quad.rect[0] >= row.icon_x()
            && quad.rect[0] < row.label_x()
            && quad.rect[1] >= top + row.y
            && quad.rect[1] < top + row.bottom()
    };
    assert_eq!(
        quads.iter().filter(in_the_icon_column).count(),
        1,
        "the column should hold the icon's one glyph, not {:?}",
        mdedit_app::file_icon::Icon::Note.badge(),
    );
}

// ---------------------------------------------------------------------------
// The active file is revealed (MDEDIT-197).
// ---------------------------------------------------------------------------

/// The pane's visible height, as the editor computes it: the window less the status bar and the
/// formatting bar the pane starts below.
fn pane_visible_height() -> f32 {
    HEIGHT - mdedit_app::status::BAR_HEIGHT - mdedit_app::toolbar::HEIGHT - HEADER_HEIGHT
}

fn row_of(editor: &Editor<Grid>, index: usize) -> Option<pane::RowRect> {
    editor
        .row_rects()
        .iter()
        .copied()
        .find(|row| row.index == index)
}

#[test]
fn the_active_file_is_scrolled_into_view() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 40, "# One\n\ntext\n");
    editor.toggle_chrome();
    editor.workspace_mut().activate(35).unwrap();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let row = row_of(&editor, 35).expect("the active file's row should be laid out");
    assert!(
        row.y >= HEADER_HEIGHT,
        "its top is below the header: {}",
        row.y
    );
    assert!(
        row.bottom() <= HEADER_HEIGHT + pane_visible_height(),
        "its bottom is inside the pane: {} of {}",
        row.bottom(),
        HEADER_HEIGHT + pane_visible_height()
    );
}

#[test]
fn showing_the_pane_reveals_the_active_file() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 40, "# One\n\ntext\n");
    editor.toggle_chrome();
    editor.workspace_mut().activate(35).unwrap();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let row = row_of(&editor, 35).expect("the active file's row should be laid out");
    assert!(row.y >= HEADER_HEIGHT && row.bottom() <= HEADER_HEIGHT + pane_visible_height());
}

#[test]
fn a_hand_scroll_is_not_undone_by_the_next_frame() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 40, "# One\n\ntext\n");
    editor.toggle_chrome();
    editor.workspace_mut().activate(35).unwrap();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let revealed = editor.row_rects()[0].index;

    assert!(editor.scroll_pane(-ROW_HEIGHT * 3.0));
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let by_hand = editor.row_rects()[0].index;
    assert!(
        by_hand < revealed,
        "the hand scrolled up: {by_hand} from {revealed}"
    );

    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(
        editor.row_rects()[0].index,
        by_hand,
        "the active file has not changed, so the list stays where it was put"
    );
}

/// The pane ends where the status bar begins, at any device scale. At a scale of one the window's
/// height divided by it and multiplied by it are the same number.
#[test]
fn the_pane_runs_down_to_the_status_bar_at_any_scale() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
        editor.with_config(mdedit_app::config::Config {
            theme: mdedit_app::view::ThemeChoice::Dark,
            ..mdedit_app::config::Config::default()
        });
        editor.toggle_chrome();
        let quads = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);

        let panel = mdedit_app::view::Theme::dark().panel;
        let panel = [panel.r, panel.g, panel.b, panel.a];
        let pane = quads
            .iter()
            .find(|quad| {
                quad.colour == panel && quad.rect[0] == 0.0 && quad.rect[2] == DEFAULT_WIDTH * scale
            })
            .unwrap_or_else(|| panic!("a pane at scale {scale}"));

        assert_eq!(
            pane.rect[1],
            mdedit_app::toolbar::HEIGHT * scale,
            "it starts under the formatting bar"
        );
        assert_eq!(
            pane.rect[1] + pane.rect[3],
            (HEIGHT - mdedit_app::status::BAR_HEIGHT) * scale,
            "and ends at the status bar's top, at scale {scale}"
        );
    }
}

/// The close mark sits in the middle of its region, at any scale: the glyph's own width counted, as
/// much room either side.
#[test]
fn the_close_mark_is_centred_in_its_region_at_any_scale() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
        editor.toggle_chrome();
        let quads = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);

        let row = row_of(&editor, 0).expect("the first file's row");
        let (close_x, close_width) = row.close_region();
        let top = (mdedit_app::toolbar::HEIGHT + row.y) * scale;
        let marks: Vec<f32> = quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= close_x * scale
                    && quad.rect[0] < DEFAULT_WIDTH * scale
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + ROW_HEIGHT * scale
            })
            .map(|quad| quad.rect[0])
            .collect();

        assert_eq!(marks.len(), 1, "one mark in the region at scale {scale}");
        assert_eq!(
            marks[0] + ADVANCE * scale / 2.0,
            (close_x + close_width / 2.0) * scale,
            "scale {scale}"
        );
    }
}

// ---------------------------------------------------------------------------
// The header, hover and the close cross (MDEDIT-229).
// ---------------------------------------------------------------------------

/// Glyph quads inside row `index`'s close region, which is where a cross or a dot is drawn.
fn marks_in_row(quads: &[mdedit_app::gpu::QuadInstance], row: pane::RowRect) -> usize {
    let (close_x, _) = row.close_region();
    let top = mdedit_app::toolbar::HEIGHT + row.y;
    quads
        .iter()
        .filter(|quad| {
            quad.uv != [0.0, 0.0, 1.0, 1.0]
                && quad.rect[0] >= close_x
                && quad.rect[0] < DEFAULT_WIDTH
                && quad.rect[1] >= top
                && quad.rect[1] < top + ROW_HEIGHT
        })
        .count()
}

fn row_y(row: usize) -> f32 {
    mdedit_app::toolbar::HEIGHT
        + HEADER_HEIGHT
        + ROW_HEIGHT * f32::from(u8::try_from(row).unwrap_or(0))
        + 2.0
}

#[test]
fn a_click_in_the_header_does_nothing() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.workspace_mut().activate(1).unwrap();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let left = editor.content_rect().left_edge();
    let top = editor
        .content_rect()
        .to_window(0.0, 0.0, Offset::down(0.0))
        .1;
    editor.click_at(
        left + 3.0 * ADVANCE,
        top + LINE_HEIGHT * 2.0 + LINE_HEIGHT / 2.0,
    );
    let selection = editor.document().selection();
    assert!(
        selection.head() != mdedit_offsets::ByteOffset::ZERO,
        "the caret has to be somewhere a stray click would move it from"
    );

    for x in [20.0, DEFAULT_WIDTH - 2.0] {
        let y = mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT / 2.0;
        assert!(
            editor.click(x, y),
            "the header takes the click rather than letting it through"
        );
        assert_eq!(editor.workspace().active(), Some(1));
        assert_eq!(editor.document().selection(), selection);
    }
}

#[test]
fn the_pointer_over_a_row_hovers_it_and_leaving_clears_it() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    assert!(editor.hover(20.0, row_y(2)), "a new row owes a redraw");
    assert_eq!(editor.pane_hover(), Some(2));
    assert!(
        !editor.hover(30.0, row_y(2) + 3.0),
        "moving inside the same row owes none"
    );
    assert!(editor.hover(DEFAULT_WIDTH + 50.0, row_y(2)), "off the pane");
    assert_eq!(editor.pane_hover(), None);
    assert!(editor.hover(20.0, row_y(1)));
    assert!(
        editor.hover(20.0, mdedit_app::toolbar::HEIGHT + 4.0),
        "the header is on no row"
    );
    assert_eq!(editor.pane_hover(), None);
}

#[test]
fn the_cross_shows_on_the_hovered_and_active_rows_only() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "# One\n\ntext\n");
    editor.toggle_chrome();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let rows = editor.row_rects().to_vec();
    assert_eq!(marks_in_row(&quads, rows[0]), 1, "the active row");
    assert_eq!(marks_in_row(&quads, rows[1]), 0, "an idle row");
    assert_eq!(marks_in_row(&quads, rows[2]), 0, "an idle row");

    editor.hover(20.0, row_y(2));
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(marks_in_row(&quads, rows[1]), 0);
    assert_eq!(marks_in_row(&quads, rows[2]), 1, "the hovered row");
}

#[test]
fn a_click_on_an_idle_rows_hidden_cross_still_closes_it() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert!(editor.click(DEFAULT_WIDTH - 4.0, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 2, "the region is there");
}

#[test]
fn the_wheel_over_the_header_scrolls_the_list_not_the_document() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 60, "# One\n\ntext\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.move_pointer(20.0, mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT / 2.0);
    let rows_before = editor.row_rects()[0].index;
    let document_before = editor.scroll_offset();
    editor.wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -5.0));
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert!(editor.row_rects()[0].index > rows_before, "the list moved");
    assert_eq!(editor.scroll_offset(), document_before);
}

#[test]
fn closing_a_row_and_scrolling_both_clear_the_hover() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 60, "x\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.hover(20.0, row_y(2));
    assert_eq!(editor.pane_hover(), Some(2));
    editor.click(DEFAULT_WIDTH - 4.0, row_y(2));
    assert_eq!(editor.pane_hover(), None, "the row is gone");

    editor.hover(20.0, row_y(2));
    assert_eq!(editor.pane_hover(), Some(2));
    assert!(editor.scroll_pane(ROW_HEIGHT * 3.0));
    assert_eq!(editor.pane_hover(), None, "the rows moved");
}

#[test]
fn the_header_names_the_open_count() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let three = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let in_header = |quads: &[mdedit_app::gpu::QuadInstance]| {
        quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] < DEFAULT_WIDTH
                    && quad.rect[1] >= mdedit_app::toolbar::HEIGHT
                    && quad.rect[1] < mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT
            })
            .count()
    };
    assert!(
        in_header(&three)
            >= "OPEN FILES · 3"
                .chars()
                .filter(|c| !c.is_whitespace())
                .count(),
        "the header's text is drawn in its band"
    );
}

#[test]
fn the_pane_draws_a_divider_at_its_right_edge() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let line = mdedit_app::view::Theme::default().line;
    let divider = quads.iter().find(|quad| {
        quad.colour == [line.r, line.g, line.b, line.a]
            && quad.rect[0] == DEFAULT_WIDTH - 1.0
            && quad.rect[2] == 1.0
    });
    assert!(divider.is_some(), "a 1 px hairline at the right edge");
}

#[test]
fn the_active_row_wears_the_accent_bar() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let accent = mdedit_app::view::Theme::default().tab_modified;
    let bars: Vec<_> = quads
        .iter()
        .filter(|quad| {
            quad.colour == [accent.r, accent.g, accent.b, accent.a]
                && quad.rect[2] == pane::ACCENT_WIDTH
        })
        .collect();
    assert_eq!(bars.len(), 1, "one active row, one bar");
    assert_eq!(bars[0].rect[0], pane::PILL_INSET_X);
}

type Quad = mdedit_app::gpu::QuadInstance;

fn rgba(colour: mdedit_app::view::Rgba) -> [f32; 4] {
    [colour.r, colour.g, colour.b, colour.a]
}

fn dark_editor(dir: &TempDir, count: usize, contents: &str) -> Editor<Grid> {
    let mut editor = editor_with_files(dir, count, contents);
    editor.with_config(mdedit_app::config::Config {
        theme: mdedit_app::view::ThemeChoice::Dark,
        ..mdedit_app::config::Config::default()
    });
    editor.toggle_chrome();
    editor
}

/// A row's pill in physical pixels, its top edge `y` logical pixels down the window.
fn pill(y: f32, scale: f32) -> [f32; 4] {
    [
        pane::PILL_INSET_X * scale,
        (y + pane::PILL_INSET_Y) * scale,
        (DEFAULT_WIDTH - pane::PILL_INSET_X * 2.0) * scale,
        (ROW_HEIGHT - pane::PILL_INSET_Y * 2.0) * scale,
    ]
}

/// The bar inside that pill's left edge, clear of its corners.
fn accent_bar(y: f32, scale: f32) -> [f32; 4] {
    let [x, pill_y, _, height] = pill(y, scale);
    [
        x,
        pill_y + pane::PILL_RADIUS * scale,
        pane::ACCENT_WIDTH * scale,
        height - pane::PILL_RADIUS * 2.0 * scale,
    ]
}

/// The active and hovered fills are rounded, and only they and the accent bar are (MDEDIT-231).
#[test]
fn the_active_and_hovered_fills_are_inset_rounded_pills() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = dark_editor(&dir, 3, "x\n");
        let _ = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);
        editor.hover(20.0, row_y(2));
        let quads = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);

        let theme = mdedit_app::view::Theme::dark();
        let top = mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT;
        let rounded: Vec<_> = quads
            .iter()
            .filter(|quad| quad.radius != 0.0)
            .map(|quad| (quad.rect, quad.colour, quad.radius))
            .collect();
        assert_eq!(
            rounded,
            [
                (
                    pill(top, scale),
                    rgba(theme.pane_active),
                    pane::PILL_RADIUS * scale
                ),
                (
                    accent_bar(top, scale),
                    rgba(theme.tab_modified),
                    pane::ACCENT_WIDTH / 2.0 * scale
                ),
                (
                    pill(top + ROW_HEIGHT * 2.0, scale),
                    rgba(theme.pane_hover),
                    pane::PILL_RADIUS * scale
                ),
            ],
            "at scale {scale}"
        );
    }
}

fn has(quads: &[Quad], rect: [f32; 4], colour: mdedit_app::view::Rgba) -> bool {
    quads
        .iter()
        .any(|quad| quad.rect == rect && quad.colour == rgba(colour))
}

/// Every fill the pane draws, at a scale of two: each is its logical geometry doubled.
#[test]
fn the_panes_fills_sit_at_twice_the_logical_geometry() {
    let scale = 2.0;
    let dir = TempDir::new().unwrap();
    let mut editor = dark_editor(&dir, 3, "x\n");
    let _ = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);
    editor.hover(20.0, row_y(2));
    let quads = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);

    let theme = mdedit_app::view::Theme::dark();
    let top = mdedit_app::toolbar::HEIGHT;
    let pane_height = HEIGHT - mdedit_app::status::BAR_HEIGHT - top;
    let row = |index: f32| top + HEADER_HEIGHT + ROW_HEIGHT * index;

    assert!(has(&quads, pill(row(0.0), scale), theme.pane_active));
    assert!(has(&quads, accent_bar(row(0.0), scale), theme.tab_modified));
    assert!(has(&quads, pill(row(2.0), scale), theme.pane_hover));
    assert!(has(
        &quads,
        [
            0.0,
            top * scale,
            DEFAULT_WIDTH * scale,
            HEADER_HEIGHT * scale
        ],
        theme.panel
    ));
    assert!(has(
        &quads,
        [
            DEFAULT_WIDTH * scale - scale,
            top * scale,
            scale,
            pane_height * scale
        ],
        theme.line
    ));
    // The title's first glyph: its x is the label inset, its y the header's baseline, both doubled.
    let title = [14.0 * scale, (top + HEADER_HEIGHT * 0.65) * scale - 1.0];
    assert!(
        quads
            .iter()
            .any(|quad| quad.rect[0] == title[0] && (quad.rect[1] - title[1]).abs() < 0.001),
        "the title sits on the header's baseline at {title:?}"
    );
}

/// Active and hovered rows are two different fills, an idle row has neither.
#[test]
fn the_active_and_hovered_rows_are_drawn_differently() {
    let dir = TempDir::new().unwrap();
    let mut editor = dark_editor(&dir, 3, "x\n");
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.hover(20.0, row_y(2));
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let theme = mdedit_app::view::Theme::dark();
    let fill = |index: f32| {
        let y = mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT + ROW_HEIGHT * index;
        quads
            .iter()
            .filter(|quad| quad.rect == pill(y, 1.0))
            .map(|quad| quad.colour)
            .collect::<Vec<_>>()
    };
    assert_eq!(fill(0.0), [rgba(theme.pane_active)]);
    assert!(fill(1.0).is_empty());
    assert_eq!(fill(2.0), [rgba(theme.pane_hover)]);
}

#[test]
fn an_unsaved_row_wears_a_dot_and_a_saved_one_a_cross() {
    let dir = TempDir::new().unwrap();
    let mut editor = dark_editor(&dir, 2, "x\n");
    let theme = mdedit_app::view::Theme::dark();
    let colours = |quads: &[Quad], row: pane::RowRect| {
        let (close_x, _) = row.close_region();
        let top = mdedit_app::toolbar::HEIGHT + row.y;
        quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= close_x
                    && quad.rect[0] < DEFAULT_WIDTH
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + ROW_HEIGHT
            })
            .map(|quad| quad.colour)
            .collect::<Vec<_>>()
    };
    let drew = |editor: &Editor<Grid>, text: &str| {
        editor
            .text_backend()
            .texts()
            .iter()
            // At a row's size: the toolbar's list button is a bullet too, set smaller.
            .any(|(laid, size)| laid == text && *size > 12.0)
    };

    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let row = editor.row_rects()[0];
    assert_eq!(colours(&quads, row), [rgba(theme.marker)]);
    assert!(drew(&editor, "×") && !drew(&editor, "•"));

    editor.insert_text("y");
    let quads = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(colours(&quads, row), [rgba(theme.tab_modified)]);
    assert!(drew(&editor, "•"));
}

#[test]
fn the_header_is_set_smaller_than_the_names() {
    let dir = TempDir::new().unwrap();
    let mut editor = dark_editor(&dir, 2, "x\n");
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    let size = |text: &str| {
        editor
            .text_backend()
            .texts()
            .iter()
            .find(|(laid, _)| laid == text)
            .map(|(_, size)| *size)
            .unwrap()
    };
    assert!(size("OPEN FILES · 2") < size("file-0.md"));
}

/// With the strip showing there is no header band to claim the wheel.
#[test]
fn the_wheel_where_the_header_would_be_scrolls_the_document_under_the_strip() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 1, &"line\n\n".repeat(200));
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.move_pointer(20.0, mdedit_app::toolbar::HEIGHT + HEADER_HEIGHT / 2.0);
    let before = editor.scroll_offset();
    editor.wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -5.0));
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert!(editor.scroll_offset() > before);
}

/// The wheel's clamp is the frame's: it reaches the last row and stops there.
#[test]
fn scrolling_to_the_end_shows_the_last_row_whole_and_moves_no_further() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 40, "x\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert!(editor.scroll_pane(100_000.0));
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);

    let last = row_of(&editor, 39).expect("the last row");
    assert_eq!(last.bottom(), HEADER_HEIGHT + pane_visible_height());
    assert!(!editor.scroll_pane(1.0), "already at the end");
}

/// A menu opened while a row is hovered: the first move over it changes both, and owes a redraw.
#[test]
fn moving_into_a_menu_from_a_hovered_row_redraws() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.hover(20.0, row_y(1));

    let button = editor
        .toolbar_buttons()
        .iter()
        .find(|button| button.action == mdedit_app::toolbar::Action::Headings)
        .copied()
        .expect("the headings button");
    editor.click(
        button.x + button.width / 2.0,
        mdedit_app::toolbar::HEIGHT / 2.0,
    );
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    assert_eq!(editor.pane_hover(), Some(1), "a click does not clear it");

    let (x, y) = editor.menu_at().expect("the menu is open");
    assert!(editor.hover(
        x + 4.0,
        y + mdedit_app::popup::MARGIN + mdedit_app::popup::ROW_HEIGHT / 2.0
    ));
}

/// A tooltip showing for one row, and the pointer moves to the next: both change at once.
#[test]
fn leaving_a_row_with_its_tooltip_up_redraws() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 3, "x\n");
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    editor.hover(20.0, row_y(1));
    assert!(editor.on_dwell());
    assert!(editor.hover(20.0, row_y(2)));
    assert_eq!(editor.tooltip(), None);
}

// ---------------------------------------------------------------------------
// The folder after a row's name (MDEDIT-230).
// ---------------------------------------------------------------------------

/// A pane over one file per `(folder, name)`, the first showing.
fn editor_with_paths(dir: &TempDir, paths: &[(&str, &str)]) -> Editor<Grid> {
    let mut workspace = Workspace::new();
    for (folder, name) in paths {
        let folder = dir.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        std::fs::write(&path, "x\n").unwrap();
        workspace.add(path);
    }
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.toggle_chrome();
    editor
}

/// The left edges of the folder's glyphs in row `row`: what is drawn in `pane_folder` before the
/// cross.
fn folder_glyphs(editor: &mut Editor<Grid>, row: usize, scale: f32) -> Vec<f32> {
    let quads = editor.build_frame(WIDTH * scale, HEIGHT * scale, scale);
    let rect = row_of(editor, row).expect("the row");
    let top = (mdedit_app::toolbar::HEIGHT + rect.y) * scale;
    let folder = rgba(mdedit_app::view::Theme::dark().pane_folder);
    let (close_x, _) = rect.close_region();
    quads
        .iter()
        .filter(|quad| {
            quad.uv != [0.0, 0.0, 1.0, 1.0]
                && quad.colour == folder
                && quad.rect[0] < close_x * scale
                && quad.rect[1] >= top
                && quad.rect[1] < top + ROW_HEIGHT * scale
        })
        .map(|quad| quad.rect[0])
        .collect()
}

fn dark(mut editor: Editor<Grid>) -> Editor<Grid> {
    editor.with_config(mdedit_app::config::Config {
        theme: mdedit_app::view::ThemeChoice::Dark,
        chrome: Chrome::Pane,
        ..mdedit_app::config::Config::default()
    });
    editor
}

/// Where `count` folder glyphs sit after a name of `name` characters, the gap included.
fn after_a_name_of(name: usize, count: usize, scale: f32) -> Vec<f32> {
    let row = pane::layout(1, 400.0, 0.0, DEFAULT_WIDTH)[0];
    #[allow(clippy::cast_precision_loss)]
    (0..count)
        .map(|n| (row.label_x() + ADVANCE * (name + n) as f32 + 6.0) * scale)
        .collect()
}

#[test]
fn two_files_of_one_name_are_told_apart_by_their_folders() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = dark(editor_with_paths(
            &dir,
            &[("alpha", "README.md"), ("be", "README.md")],
        ));

        assert_eq!(
            folder_glyphs(&mut editor, 0, scale),
            after_a_name_of(9, 5, scale),
            "scale {scale}"
        );
        assert_eq!(
            folder_glyphs(&mut editor, 1, scale),
            after_a_name_of(9, 2, scale),
            "scale {scale}"
        );
        let laid = editor.text_backend().texts();
        for folder in ["alpha", "be"] {
            assert!(laid.iter().any(|(text, _)| text == folder), "{folder}");
        }
    }
}

#[test]
fn an_untitled_row_draws_no_folder() {
    let dir = TempDir::new().unwrap();
    let mut workspace = Workspace::new();
    workspace.add_untitled();
    let mut editor = dark(Editor::with_workspace(workspace, Grid::new()));
    assert_eq!(folder_glyphs(&mut editor, 0, 1.0), Vec::<f32>::new());
    drop(dir);
}

/// The label column holds 18 of the stub's characters, so a name of 11 leaves the folder all its 6
/// glyphs, 12 leaves 4 and an ellipsis, and 13 leaves 3 and one. Fewer than three kept is no folder,
/// so 14 has none, where it had three glyphs before MDEDIT-238.
#[test]
fn the_name_keeps_priority_over_the_folder() {
    for (name, drawn) in [
        (11, 6),
        (12, 5),
        (13, 4),
        (14, 0),
        (15, 0),
        (18, 0),
        (30, 0),
    ] {
        let dir = TempDir::new().unwrap();
        let file = format!("{}.md", "a".repeat(name - 3));
        let mut editor = dark(editor_with_paths(&dir, &[("folder", &file)]));
        assert_eq!(
            folder_glyphs(&mut editor, 0, 1.0),
            after_a_name_of(name, drawn, 1.0),
            "a name of {name}"
        );
    }
}

/// A long folder is cut with an ellipsis, short of the cross.
#[test]
fn a_long_folder_is_cut_before_the_close_region() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = dark(editor_with_paths(
            &dir,
            &[("a-very-long-folder-name", "a.md")],
        ));
        // 144 px, less the name's 32 and the gap's 6, is 106: 12 glyphs and the ellipsis, which
        // starts where the thirteenth would.
        let drawn = folder_glyphs(&mut editor, 0, scale);
        assert_eq!(drawn, after_a_name_of(4, 13, scale), "scale {scale}");

        let row = row_of(&editor, 0).expect("the row");
        assert!(drawn[12] + ADVANCE * scale <= row.close_region().0 * scale);
    }
}

// ---------------------------------------------------------------------------
// A name or folder that does not fit ends in an ellipsis (MDEDIT-238).
// ---------------------------------------------------------------------------

/// Whether the last quad is a different glyph from the first. The stub gives each character its own
/// glyph, except `…`, which has one of its own, so after a run of one letter only an ellipsis differs.
fn ends_on_another_glyph(quads: &[mdedit_app::gpu::QuadInstance]) -> bool {
    quads
        .last()
        .zip(quads.first())
        .is_some_and(|(last, first)| last.uv != first.uv)
}

/// The quads in row `row`'s label column when the window is `window` wide: the name, the folder and
/// any ellipsis, or only those drawn in `colour`.
fn label_quads(
    editor: &mut Editor<Grid>,
    row: usize,
    window: f32,
    scale: f32,
    colour: Option<mdedit_app::view::Rgba>,
) -> Vec<mdedit_app::gpu::QuadInstance> {
    let quads = editor.build_frame(window * scale, HEIGHT * scale, scale);
    let rect = row_of(editor, row).expect("the row");
    let top = (mdedit_app::toolbar::HEIGHT + rect.y) * scale;
    let (close_x, _) = rect.close_region();
    let colour = colour.map(rgba);
    quads
        .into_iter()
        .filter(|quad| {
            quad.uv != [0.0, 0.0, 1.0, 1.0]
                && colour.is_none_or(|c| quad.colour == c)
                && quad.rect[0] >= rect.label_x() * scale
                && quad.rect[0] < close_x * scale
                && quad.rect[1] >= top
                && quad.rect[1] < top + ROW_HEIGHT * scale
        })
        .collect()
}

/// Whether the ellipsis was laid out. The stub gives every letter one glyph, so the ellipsis shows
/// as a quad only by count; its laying out is what says it was asked for.
fn ellipsis_laid_out(editor: &Editor<Grid>) -> bool {
    editor
        .text_backend()
        .texts()
        .iter()
        .any(|(text, _)| text == "\u{2026}")
}

/// Forty of the stub's characters: 320 px, more than the default pane's 144 px label column.
fn long_name() -> String {
    "n".repeat(40)
}

#[test]
fn a_name_that_does_not_fit_ends_in_an_ellipsis_in_its_own_colour() {
    let theme = mdedit_app::view::Theme::dark();
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let name = format!("{}.md", "n".repeat(37));
        let mut editor = dark(editor_with_paths(&dir, &[("one", &name), ("two", &name)]));
        let row = pane::layout(2, 400.0, 0.0, DEFAULT_WIDTH)[0];
        // 144 px of label column, and the ellipsis takes 8 of it: 17 glyphs, then the ellipsis.
        let ellipsis_x = (row.label_x() + ADVANCE * 17.0) * scale;

        for (index, colour) in [(0, theme.text), (1, theme.pane_text)] {
            let quads = label_quads(&mut editor, index, WIDTH, scale, Some(colour));
            assert_eq!(quads.len(), 18, "scale {scale}, row {index}");
            assert_eq!(quads.last().expect("a quad").rect[0], ellipsis_x);
            assert!(ends_on_another_glyph(&quads), "scale {scale}, row {index}");
        }
    }
}

#[test]
fn a_name_that_fits_exactly_has_no_ellipsis_and_one_more_character_does() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = dark(editor_with_paths(&dir, &[("one", &"n".repeat(18))]));
        let exact = label_quads(&mut editor, 0, WIDTH, scale, None);
        assert_eq!(exact.len(), 18, "scale {scale}");
        assert!(!ellipsis_laid_out(&editor), "scale {scale}");

        let dir = TempDir::new().unwrap();
        let mut editor = dark(editor_with_paths(&dir, &[("one", &"n".repeat(19))]));
        let one_more = label_quads(&mut editor, 0, WIDTH, scale, None);
        let row = pane::layout(1, 400.0, 0.0, DEFAULT_WIDTH)[0];
        assert_eq!(one_more.len(), 18, "scale {scale}");
        assert_eq!(
            one_more.last().expect("a quad").rect[0],
            (row.label_x() + ADVANCE * 17.0) * scale
        );
        assert!(ellipsis_laid_out(&editor), "scale {scale}");
    }
}

#[test]
fn dragging_the_edge_wider_brings_the_name_back_and_narrower_cuts_it_again() {
    let dir = TempDir::new().unwrap();
    let mut editor = dark(editor_with_paths(&dir, &[("one", &long_name())]));
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);

    assert_eq!(label_quads(&mut editor, 0, WIDE, 1.0, None).len(), 18);

    drag(&mut editor, 201.0, 401.0);
    let wide = label_quads(&mut editor, 0, WIDE, 1.0, None);
    assert_eq!(
        wide.len(),
        40,
        "320 px fits the 344 px the wider pane leaves"
    );

    drag(&mut editor, 401.0, 201.0);
    assert_eq!(label_quads(&mut editor, 0, WIDE, 1.0, None).len(), 18);
}

#[test]
fn no_name_or_folder_passes_the_label_column_at_any_pane_width() {
    for scale in [1.0, 2.0] {
        for width in [140.0, 200.0, 333.0, 480.0] {
            let dir = TempDir::new().unwrap();
            let mut editor = dark(editor_with_paths(
                &dir,
                &[("a-very-long-folder-name", &long_name())],
            ));
            let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
            drag(&mut editor, 201.0, width + 1.0);
            let quads = editor.build_frame(WIDE * scale, HEIGHT * scale, scale);
            let row = row_of(&editor, 0).expect("the row");
            let top = (mdedit_app::toolbar::HEIGHT + row.y) * scale;
            let (close_x, close_width) = row.close_region();
            // The marker is the one thing allowed in the close region, at its own known position.
            // The document shares the row's band to the right of the pane, so stop at its edge.
            let marker_x = (close_x + close_width / 2.0 - 4.0) * scale;
            let pane_right = (close_x + close_width) * scale;
            let mut seen = 0;
            for quad in quads.iter().filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + ROW_HEIGHT * scale
                    && quad.rect[0] < pane_right
                    && (quad.rect[0] - marker_x).abs() >= 0.5
            }) {
                seen += 1;
                assert!(
                    quad.rect[0] + ADVANCE * scale <= close_x * scale,
                    "width {width}, scale {scale}: a glyph at {} runs past {}",
                    quad.rect[0],
                    close_x * scale
                );
            }
            assert!(seen > 0, "width {width}, scale {scale}");
        }
    }
}

#[test]
fn a_folder_that_does_not_fit_ends_in_an_ellipsis() {
    let dir = TempDir::new().unwrap();
    let folder = "n".repeat(27);
    let mut editor = dark(editor_with_paths(&dir, &[(&folder, "a.md")]));
    let theme = mdedit_app::view::Theme::dark();
    let quads = label_quads(&mut editor, 0, WIDTH, 1.0, Some(theme.pane_folder));
    assert_eq!(quads.len(), 13, "12 glyphs and the ellipsis");
    assert!(ends_on_another_glyph(&quads));
}

#[test]
fn the_ellipsis_is_laid_out_once_however_many_frames_draw_it() {
    let dir = TempDir::new().unwrap();
    let mut editor = dark(editor_with_paths(&dir, &[("one", &long_name())]));
    for _ in 0..5 {
        let _ = editor.build_frame(WIDTH, HEIGHT, 1.0);
    }
    let laid = editor
        .text_backend()
        .texts()
        .iter()
        .filter(|(text, _)| text == "\u{2026}")
        .count();
    assert_eq!(laid, 1);
}

// ---------------------------------------------------------------------------
// Resizing by the edge (MDEDIT-232).
// ---------------------------------------------------------------------------

/// Wide enough that half of it is past the widest the pane goes.
const WIDE: f32 = 1200.0;

/// A height in the pane below three rows, where only the edge is under the pointer.
const EDGE_Y: f32 = 250.0;

fn move_to(editor: &mut Editor<Grid>, x: f32, y: f32) {
    let _ = editor.move_pointer(x, y);
    editor.on_pointer_moved((x, y));
}

fn drag(editor: &mut Editor<Grid>, from: f32, to: f32) {
    assert!(editor.click(from, EDGE_Y));
    move_to(editor, to, EDGE_Y);
    editor.release_left();
}

fn saved(editor: &Editor<Grid>) -> f32 {
    editor.settings().config().pane_width
}

/// The pane's drawn width, as the document's left edge sees it.
fn drawn(editor: &mut Editor<Grid>, window: f32) -> f32 {
    let _ = editor.build_frame(window, HEIGHT, 1.0);
    editor.content_rect().left_edge() - MARGIN
}

/// A pane editor over a settings file holding `json`.
fn editor_with_settings(dir: &TempDir, json: &str, window: f32) -> Editor<Grid> {
    let file = dir.path().join("config.json");
    std::fs::write(&file, json).unwrap();
    let mut editor = editor_with_files(dir, 3, "one two three\n");
    editor.with_settings(mdedit_app::config::Settings::at(file));
    let _ = editor.build_frame(window, HEIGHT, 1.0);
    editor
}

fn paned(dir: &TempDir) -> Editor<Grid> {
    editor_with_settings(dir, r#"{"chrome":"pane","theme":"dark"}"#, WIDE)
}

/// Everything the pane draws at `width`, in physical pixels.
fn assert_drawn_at(editor: &mut Editor<Grid>, width: f32, scale: f32) {
    let _ = editor.build_frame(WIDE * scale, HEIGHT * scale, scale);
    editor.hover(20.0, row_y(2));
    let quads = editor.build_frame(WIDE * scale, HEIGHT * scale, scale);
    let theme = mdedit_app::view::Theme::dark();
    let top = mdedit_app::toolbar::HEIGHT;
    let height = HEIGHT - mdedit_app::status::BAR_HEIGHT - top;
    let at = format!("width {width} at scale {scale}");

    assert_eq!(editor.content_rect().left_edge(), width + MARGIN, "{at}");
    for (rect, colour) in [
        ([0.0, top, width, height], theme.panel),
        ([0.0, top, width, HEADER_HEIGHT], theme.panel),
        ([width - 1.0, top, 1.0, height], theme.line),
    ] {
        let rect = rect.map(|side| side * scale);
        assert!(has(&quads, rect, colour), "{rect:?}: {at}");
    }
    let pill_width = (width - pane::PILL_INSET_X * 2.0) * scale;
    for (index, colour) in [(0.0, theme.pane_active), (2.0, theme.pane_hover)] {
        let mut rect = pill(top + HEADER_HEIGHT + ROW_HEIGHT * index, scale);
        rect[2] = pill_width;
        assert!(has(&quads, rect, colour), "{rect:?}: {at}");
    }
    let row = editor.row_rects()[0];
    assert_eq!(row.width, width, "{at}");
    assert_eq!(row.close_region(), (width - 24.0, 24.0), "{at}");
    let row_top = (top + row.y) * scale;
    assert!(
        quads.iter().any(|quad| {
            quad.uv != [0.0, 0.0, 1.0, 1.0]
                && quad.rect[0] + ADVANCE * scale / 2.0 == (width - 12.0) * scale
                && quad.rect[1] >= row_top
                && quad.rect[1] < row_top + ROW_HEIGHT * scale
        }),
        "the cross follows the edge: {at}"
    );
}

#[test]
fn dragging_the_edge_moves_everything_the_pane_draws() {
    for scale in [1.0, 2.0] {
        let dir = TempDir::new().unwrap();
        let mut editor = paned(&dir);
        let _ = editor.build_frame(WIDE * scale, HEIGHT * scale, scale);

        drag(&mut editor, 201.0, 301.0);
        assert_eq!(saved(&editor), 300.0, "the grab offset is kept");
        assert_drawn_at(&mut editor, 300.0, scale);

        drag(&mut editor, 299.0, 149.0);
        assert_eq!(saved(&editor), 150.0);
        assert_drawn_at(&mut editor, 150.0, scale);
    }
}

#[test]
fn the_width_is_drawn_while_the_button_is_still_down_and_saved_on_release() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(199.0, EDGE_Y));
    move_to(&mut editor, 259.0, EDGE_Y);
    assert_eq!(drawn(&mut editor, WIDE), 260.0);
    assert_eq!(saved(&editor), 200.0, "not until the release");
    assert!(!editor.settings().is_dirty());

    editor.release_left();
    assert_eq!(saved(&editor), 260.0);
    move_to(&mut editor, 400.0, EDGE_Y);
    assert_eq!(drawn(&mut editor, WIDE), 260.0, "the release let go");
}

#[test]
fn the_drag_stops_at_both_limits() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    drag(&mut editor, 200.0, 900.0);
    assert_eq!(saved(&editor), pane::MAX_WIDTH);
    assert_eq!(drawn(&mut editor, WIDE), 480.0);
    drag(&mut editor, 480.0, 5.0);
    assert_eq!(saved(&editor), pane::MIN_WIDTH);
    assert_eq!(drawn(&mut editor, WIDE), 140.0);
}

#[test]
fn the_half_window_cap_leaves_the_saved_width_alone() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":400}"#, WIDTH);
    assert_eq!(drawn(&mut editor, WIDTH), 350.0);
    assert_eq!(saved(&editor), 400.0);

    assert!(editor.click(350.0, EDGE_Y), "the edge is where it is drawn");
    move_to(&mut editor, 350.0, EDGE_Y + 30.0);
    editor.release_left();
    assert_eq!(saved(&editor), 400.0);
    assert!(!editor.settings().is_dirty(), "nothing moved along x");
    assert_eq!(drawn(&mut editor, WIDE), 400.0, "a wider window shows it");
}

#[test]
fn a_press_and_release_leaves_the_settings_clean() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(202.0, EDGE_Y));
    editor.release_left();
    assert!(!editor.settings().is_dirty());
    assert_eq!(saved(&editor), 200.0);
}

#[test]
fn a_tiny_window_caps_below_the_minimum_without_panicking() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert_eq!(drawn(&mut editor, 100.0), 50.0);
    drag(&mut editor, 50.0, 60.0);
    assert_eq!(saved(&editor), 200.0);
    // Half of this window is exactly the narrowest, so there is still nothing to choose.
    assert_eq!(drawn(&mut editor, 280.0), 140.0);
    drag(&mut editor, 140.0, 100.0);
    assert_eq!(saved(&editor), 200.0);
    for window in [2.0, 0.0] {
        let _ = editor.build_frame(window, window, 1.0);
    }
    assert!(!editor.settings().is_dirty());
}

#[test]
fn the_drawn_width_is_half_the_window_at_most() {
    assert_eq!(pane::drawn_width(200.0, 1000.0), 200.0);
    assert_eq!(pane::drawn_width(480.0, 700.0), 350.0);
    assert_eq!(pane::drawn_width(200.0, 100.0), 50.0);
    assert_eq!(pane::drawn_width(200.0, -10.0), 0.0);
}

#[test]
fn the_grab_zone_is_two_inside_and_three_outside() {
    for (x, y, on) in [
        (197.9, 10.0, false),
        (198.0, 10.0, true),
        (202.9, 10.0, true),
        (203.0, 10.0, false),
        (200.0, -0.1, false),
        (200.0, 0.0, true),
        (200.0, 99.9, true),
        (200.0, 100.0, false),
    ] {
        assert_eq!(pane::on_edge(x, y, 200.0, 100.0), on, "({x}, {y})");
    }
}

#[test]
fn the_cross_still_closes_beside_the_edge_of_a_wider_pane() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    assert!(editor.click(296.0, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 2);
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    assert!(editor.click(297.9, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 1);
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    assert!(editor.click(298.0, row_y(0)));
    assert_eq!(editor.workspace().tabs().len(), 1, "that is the edge");
}

#[test]
fn a_double_click_on_the_edge_resets_the_width() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    for _ in 0..2 {
        assert!(editor.click(300.0, EDGE_Y));
        editor.release_left();
    }
    assert_eq!(saved(&editor), pane::DEFAULT_WIDTH);
    assert_eq!(drawn(&mut editor, WIDE), 200.0);

    // The run is over, so the next press holds the edge again rather than counting on.
    drag(&mut editor, 200.0, 250.0);
    assert_eq!(saved(&editor), 250.0);
}

#[test]
fn a_drag_between_two_presses_is_not_a_double_click() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(200.0, EDGE_Y));
    move_to(&mut editor, 210.0, EDGE_Y);
    move_to(&mut editor, 203.0, EDGE_Y);
    editor.release_left();
    assert!(editor.click(203.0, EDGE_Y));
    editor.release_left();
    assert_eq!(saved(&editor), 203.0);
}

#[test]
fn a_press_elsewhere_between_two_presses_is_not_a_double_click() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    assert!(editor.click(300.0, EDGE_Y));
    editor.release_left();
    editor.click(500.0, EDGE_Y);
    editor.release_left();
    assert!(editor.click(300.0, EDGE_Y));
    editor.release_left();
    assert_eq!(saved(&editor), 300.0);
}

#[test]
fn the_edge_counts_with_the_systems_double_click_time() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    editor.with_double_click_interval(std::time::Duration::ZERO);
    for _ in 0..2 {
        assert!(editor.click(300.0, EDGE_Y));
        editor.release_left();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(saved(&editor), 300.0);
}

#[test]
fn a_press_on_the_edge_ends_the_documents_click_run() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    let at = editor.content_rect().to_window(8.0, 8.0, Offset::down(0.0));
    editor.click(at.0, at.1);
    editor.release_left();
    editor.click(200.0, EDGE_Y);
    editor.release_left();
    editor.click(at.0, at.1);
    assert!(editor.document().selection().is_collapsed());
}

#[test]
fn a_drag_over_the_document_selects_nothing() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    let selection = editor.document().selection();
    assert!(editor.click(200.0, EDGE_Y));
    assert!(!editor.dragging());
    let at = editor
        .content_rect()
        .to_window(80.0, 8.0, Offset::down(0.0));
    move_to(&mut editor, at.0, at.1);
    editor.release_left();
    assert_eq!(editor.document().selection(), selection);
}

#[test]
fn nothing_is_hovered_on_the_edge_or_while_it_is_held() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    editor.hover(197.0, row_y(1));
    assert_eq!(editor.pane_hover(), Some(1), "just inside the zone's side");
    assert!(
        editor.next_wake().is_some(),
        "a row with a file arms the dwell"
    );
    editor.hover(199.0, row_y(1));
    assert_eq!(editor.pane_hover(), None);
    assert_eq!(editor.next_wake(), None, "no dwell is armed");

    editor.hover(100.0, row_y(1));
    assert!(editor.click(200.0, row_y(1)));
    assert_eq!(editor.pane_hover(), None, "the press drops it");
    move_to(&mut editor, 50.0, row_y(1));
    assert_eq!(editor.pane_hover(), None);
    assert_eq!(editor.next_wake(), None);
    assert_eq!(editor.tooltip(), None);
}

/// A name is cut to what the row leaves it, whatever the pane's width.
#[test]
fn a_long_name_is_cut_where_the_pane_now_ends() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(format!("{}.md", "n".repeat(80)));
    std::fs::write(&path, "x\n").unwrap();
    let mut workspace = Workspace::new();
    workspace.add(path);
    let mut editor = Editor::with_workspace(workspace, Grid::new());
    editor.activate_saved_tab();
    editor.toggle_chrome();

    let glyphs = |editor: &mut Editor<Grid>| {
        let quads = editor.build_frame(WIDE, HEIGHT, 1.0);
        let row = editor.row_rects()[0];
        let top = mdedit_app::toolbar::HEIGHT + row.y;
        quads
            .iter()
            .filter(|quad| {
                quad.uv != [0.0, 0.0, 1.0, 1.0]
                    && quad.rect[0] >= row.label_x()
                    && quad.rect[0] < row.close_region().0
                    && quad.rect[1] >= top
                    && quad.rect[1] < top + ROW_HEIGHT
            })
            .count()
    };
    let narrow = glyphs(&mut editor);
    drag(&mut editor, 200.0, 400.0);
    let wide = glyphs(&mut editor);
    // 200 more pixels at eight a glyph.
    assert_eq!(wide - narrow, 25);
}

#[test]
fn dragging_past_half_the_window_saves_what_was_drawn() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane"}"#, WIDTH);
    drag(&mut editor, 200.0, 460.0);
    assert_eq!(saved(&editor), 350.0);
}

#[test]
fn a_capped_pane_keeps_its_wider_width_unless_dragged_narrower() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":400}"#, WIDTH);
    drag(&mut editor, 350.0, 360.0);
    assert_eq!(saved(&editor), 400.0);

    // Out and back to exactly half the window.
    assert!(editor.click(352.0, EDGE_Y));
    move_to(&mut editor, 360.0, EDGE_Y);
    move_to(&mut editor, 352.0, EDGE_Y);
    editor.release_left();
    assert_eq!(saved(&editor), 400.0);

    drag(&mut editor, 350.0, 300.0);
    assert_eq!(saved(&editor), 300.0);
}

#[test]
fn a_press_that_moves_no_more_than_the_slop_is_still_a_click() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    drag(&mut editor, 300.0, 300.0 + SLOP);
    assert_eq!(drawn(&mut editor, WIDE), 300.0);
    assert!(!editor.settings().is_dirty());

    assert!(editor.click(300.0, EDGE_Y));
    assert_eq!(saved(&editor), 200.0, "the second of a double-click");
}

#[test]
fn past_the_slop_the_edge_follows_with_the_grab_offset() {
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_settings(&dir, r#"{"chrome":"pane","pane_width":300}"#, WIDE);
    drag(&mut editor, 301.0, 301.0 + SLOP + 0.5);
    assert_eq!(saved(&editor), 300.0 + SLOP + 0.5);
}

#[test]
fn a_held_edge_ignores_the_other_buttons() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    let at = editor.content_rect().to_window(8.0, 8.0, Offset::down(0.0));
    assert!(editor.right_click_at(at.0, at.1), "before it is held");
    let selection = editor.document().selection();
    assert!(editor.click(200.0, EDGE_Y));
    assert!(!editor.right_click_at(at.0 + 40.0, at.1));
    assert_eq!(editor.document().selection(), selection);
    assert!(!editor.middle_click(20.0, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 3);
}

#[test]
fn a_middle_click_on_the_edge_closes_nothing() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(!editor.middle_click(199.0, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 3);
    assert!(editor.middle_click(197.0, row_y(1)));
    assert_eq!(editor.workspace().tabs().len(), 2);
}

#[test]
fn hiding_the_pane_lets_go_of_its_edge() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(200.0, EDGE_Y));
    move_to(&mut editor, 300.0, EDGE_Y);
    editor.toggle_chrome();
    assert_eq!(saved(&editor), 300.0, "what was reached is kept");
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    move_to(&mut editor, 400.0, EDGE_Y);
    editor.release_left();
    assert_eq!(saved(&editor), 300.0);
    editor.toggle_chrome();
    assert_eq!(drawn(&mut editor, WIDE), 300.0);
}

#[test]
fn closing_the_last_tab_lets_go_of_the_edge() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(200.0, EDGE_Y));
    move_to(&mut editor, 300.0, EDGE_Y);
    for left in [2, 1] {
        editor.apply_chord("w", false);
        assert_eq!(editor.workspace().tabs().len(), left);
        assert_eq!(editor.pointer_at(600.0, 100.0), Pointer::Resize);
    }
    editor.apply_chord("w", false);
    assert!(editor.workspace().tabs().is_empty());
    assert_eq!(saved(&editor), 300.0);
    move_to(&mut editor, 400.0, EDGE_Y);
    editor.release_left();
    assert_eq!(saved(&editor), 300.0);
}

#[test]
fn losing_focus_lets_go_of_the_edge_and_saves() {
    let dir = TempDir::new().unwrap();
    let mut editor = paned(&dir);
    assert!(editor.click(200.0, EDGE_Y));
    move_to(&mut editor, 300.0, EDGE_Y);
    editor.on_focus_lost();
    assert_eq!(saved(&editor), 300.0);
    move_to(&mut editor, 400.0, EDGE_Y);
    assert_eq!(drawn(&mut editor, WIDE), 300.0);
}

#[test]
fn a_drag_keeps_the_reading_position() {
    // Every paragraph is the same length, so the byte at the top names one.
    let paragraph = format!("{}\n\n", "word ".repeat(60));
    let dir = TempDir::new().unwrap();
    let mut editor = editor_with_files(&dir, 1, &paragraph.repeat(200));
    editor.toggle_chrome();
    let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
    editor.scroll_by(3000.0);

    let top_paragraph = |editor: &mut Editor<Grid>| {
        let _ = editor.build_frame(WIDE, HEIGHT, 1.0);
        let at = editor.content_rect().to_window(1.0, 1.0, Offset::down(0.0));
        editor.click_at(at.0, at.1);
        editor.release_left();
        editor.document().selection().head().get() / paragraph.len()
    };
    let before = top_paragraph(&mut editor);
    assert!(before > 5, "scrolled well in: {before}");
    drag(&mut editor, 200.0, 480.0);
    assert_eq!(top_paragraph(&mut editor), before);
}
