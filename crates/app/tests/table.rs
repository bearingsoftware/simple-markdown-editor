//! A table drawn as a grid (MDEDIT-126).
//!
//! Two halves, and both are testable without a window because `table.rs` takes laid-out cells rather
//! than a text engine:
//!
//! - **the model** — which bytes are cells, taken from the parse;
//! - **the placement** — where a cell's glyphs end up once the columns are sized.
//!
//! What no test here can see is whether the result looks like a table on Windows. That is the gap
//! `AGENTS.md` names, and it is why the drawing needs an eye as MDEDIT-73's rules did.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp
)]

use mdedit_app::{hit, table};
use mdedit_document::Document;
use mdedit_offsets::{Affinity, ByteOffset, ByteSpan, LayoutPos};
use mdedit_text::{FontId, FontSize, GlyphId, GlyphKey, Layout, LayoutLine, PositionedGlyph};

const TABLE: &str = "| Keys | Does |\n| --- | --- |\n| Ctrl+B | Bold |\n";

fn span(start: usize, end: usize) -> ByteSpan {
    ByteSpan::new(ByteOffset::new(start), ByteOffset::new(end))
}

/// One cell's layout: a single glyph `width` wide, so a column's width is predictable.
fn cell(width: f32) -> Layout {
    cell_sized(width, 16.0, 12.0)
}

fn cell_sized(width: f32, height: f32, baseline: f32) -> Layout {
    Layout {
        lines: vec![LayoutLine {
            baseline,
            height,
            glyphs: vec![PositionedGlyph {
                key: GlyphKey {
                    font: FontId::new(0),
                    glyph: GlyphId::new(1),
                    size: FontSize::new(16.0),
                },
                pos: LayoutPos {
                    x: 0.0,
                    y: baseline,
                },
                advance: width,
                source: span(0, 1),
            }],
            rules: Vec::new(),
        }],
    }
}

/// Where each glyph on `row` sits, left to right.
fn xs(layout: &Layout, row: usize) -> Vec<f32> {
    layout.lines[row].glyphs.iter().map(|g| g.pos.x).collect()
}

// ---- the model ----

/// The cells come from the parse, not from splitting on pipes — which is the whole reason
/// `ENABLE_TABLES` had to come with this ticket rather than before it.
#[test]
fn a_pipe_table_yields_its_cells_row_by_row() {
    let doc = Document::from(TABLE);
    let rows = table::cells(&doc, span(0, TABLE.len()));

    assert_eq!(rows.len(), 2, "a header row and one body row: {rows:?}");
    assert_eq!(rows[0].len(), 2);
    assert_eq!(rows[1].len(), 2);

    let text = |s: ByteSpan| s.slice(TABLE).trim().to_owned();
    assert_eq!(text(rows[0][0]), "Keys");
    assert_eq!(text(rows[0][1]), "Does");
    assert_eq!(text(rows[1][0]), "Ctrl+B");
    assert_eq!(text(rows[1][1]), "Bold");
}

/// **The delimiter row is not a row of cells.** It is syntax describing the columns, and counting it
/// would put an empty row between the header and the body of every table in the editor.
#[test]
fn the_delimiter_row_is_not_one_of_the_rows() {
    let doc = Document::from(TABLE);
    let rows = table::cells(&doc, span(0, TABLE.len()));

    for row in &rows {
        for cell in row {
            assert!(
                !cell.slice(TABLE).contains("---"),
                "the delimiter row leaked into the cells: {rows:?}"
            );
        }
    }
}

/// Something that is not a table yields nothing, and the caller then draws it as ordinary lines.
/// A malformed table has to degrade rather than come out as an empty grid.
#[test]
fn prose_yields_no_cells() {
    let source = "just a paragraph with a | pipe in it\n";
    let doc = Document::from(source);
    assert!(table::cells(&doc, span(0, source.len())).is_empty());
}

// ---- the rows a click resolves against ----

/// One cell's layout whose glyph carries `source`, so `hit` sees the bytes it would really see.
fn cell_from(source: ByteSpan, width: f32) -> Layout {
    let mut layout = cell(width);
    layout.lines[0].glyphs[0].source = source;
    layout
}

/// The layout and the boxes for `source`, with its cells.
fn grid_of(source: &str) -> (Vec<Vec<ByteSpan>>, table::Grid, Layout) {
    let doc = Document::from(source);
    let cells = table::cells(&doc, span(0, source.len()));
    // A cell with no text lays out to a line and no glyphs, which is what a text engine really
    // returns for one — and the whole reason a grid cannot hit-test by walking glyphs.
    let rows: Vec<Vec<Layout>> = cells
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| {
                    if c.slice(source).trim().is_empty() {
                        Layout {
                            lines: vec![LayoutLine {
                                baseline: 12.0,
                                height: 16.0,
                                glyphs: Vec::new(),
                                rules: Vec::new(),
                            }],
                        }
                    } else {
                        cell_from(*c, 40.0)
                    }
                })
                .collect()
        })
        .collect();
    let (layout, boxes) = table::assemble(&rows, &cells, source.ends_with('\n'));
    (cells, boxes, layout)
}

/// A row covers its first cell to its last. The delimiter row has no span because it is not a row:
/// its bytes are syntax, and MDEDIT-118 has the caret step over concealed syntax, not into it.
#[test]
fn a_rows_span_runs_from_its_first_cell_to_its_last() {
    let (cells, boxes, _) = grid_of(TABLE);

    assert_eq!(boxes.rows.len(), 2, "the delimiter row is not one of them");
    assert_eq!(boxes.rows[0].start(), cells[0][0].start());
    assert_eq!(boxes.rows[0].end(), cells[0][1].end());
    assert_eq!(boxes.rows[1].start(), cells[1][0].start());
    assert_eq!(boxes.rows[1].end(), cells[1][1].end());
    assert_eq!(boxes.cells, cells, "and every cell is carried too");
}

/// **The second bug the first manual look found.** A grid is the one layout that **drops** a source
/// line — the delimiter row draws as nothing — so visual row 1 is source line 2, and the caret could
/// not be placed anywhere below the header.
///
/// **Its control is gone, and deliberately** (MDEDIT-183). This used to assert that the same chunk
/// with `grid: None` placed the offset on *no* row, which was the bug it was written against: `hit`
/// counted newlines, and a layout that drops a row defeats a count. `hit` now maps rows to source
/// lines through the glyphs, which gets a dropped row right for the same reason it gets a wrapped
/// one right — so the no-mapping chunk answers `(1, 10.0)` too, and an assertion that it answers
/// nothing would be asserting the old defect rather than this ticket's rule.
///
/// What the grid's spans are still needed for is the case the glyphs cannot speak to: a cell with
/// **no glyphs in it at all**. That is `an_empty_cell_can_be_clicked_into`, and it fails without
/// them.
#[test]
fn a_click_below_the_header_lands_in_the_row_it_was_aimed_at() {
    let (cells, boxes, grid) = grid_of(TABLE);
    let body = cells[1][0].start();

    let chunk = hit::Chunk {
        layout: &grid,
        text: TABLE,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&boxes),
    };
    let (row, _) = hit::place_of(&chunk, 2, body, Affinity::Downstream)
        .expect("the body row owns its own bytes");
    assert_eq!(row, 1, "the body row is visual row 1, not source line 2");
}

/// Clicking past the last column lands at the end of *that* row's text. Counting newlines would put
/// it at the end of the delimiter row, which is bytes the caret may not occupy.
#[test]
fn clicking_past_the_last_column_lands_at_the_end_of_that_row() {
    let (cells, boxes, grid) = grid_of(TABLE);

    let chunk = hit::Chunk {
        layout: &grid,
        text: TABLE,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&boxes),
    };
    assert_eq!(hit::offset_in_row(&chunk, 1, 10_000.0), cells[1][1].end());
}

/// **The third bug a manual look found, and the one a glyph-walking hit test cannot fix.** An empty
/// cell has no glyphs, so there is nothing to land on: a click in a freshly inserted column carried
/// past it to whichever column had text next. A grid resolves the column from its boxes, so a cell
/// is clickable before anyone has typed in it.
#[test]
fn an_empty_cell_can_be_clicked_into() {
    let source = "| a |  | c |\n| --- | --- | --- |\n| 1 |  | 3 |\n";
    let (cells, boxes, grid) = grid_of(source);

    let chunk = hit::Chunk {
        layout: &grid,
        text: source,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&boxes),
    };

    // Aimed at the middle column's box, which holds nothing.
    let middle = boxes.text_left(1);
    assert_eq!(
        hit::offset_in_row(&chunk, 0, middle),
        cells[0][1].end(),
        "the click lands in the empty cell, not in the one after it"
    );

    // And the caret it puts there has somewhere to be drawn.
    let (row, x) = hit::place_of(&chunk, 2, cells[0][1].end(), Affinity::Downstream)
        .expect("the empty cell is a place");
    assert_eq!(row, 0);
    assert_eq!(x, middle, "at the empty cell's own left edge");
}

/// Every pixel of the table belongs to a column, so there is no gap between two boxes where a click
/// does nothing. MDEDIT-116 shipped that bug once in one dimension; this is the two-dimensional one.
#[test]
fn every_pixel_across_the_table_belongs_to_a_column() {
    let rows = vec![vec![cell(30.0), cell(50.0)]];
    let (_, boxes) = table::assemble(&rows, &[], false);

    let width = boxes.width();
    for step in 0_u8..64 {
        let x = width * f32::from(step) / 64.0;
        assert!(
            boxes.column_at(x) < 2,
            "x {x} fell outside both columns of a {width}-wide table"
        );
    }
    assert_eq!(
        boxes.column_at(width + 100.0),
        1,
        "past the end is the last"
    );
}

// ---- the placement ----

/// A column is as wide as its widest cell, over every row including the header. A ragged column is
/// the thing a reader's eye cannot follow.
#[test]
fn a_column_is_as_wide_as_its_widest_cell() {
    let rows = vec![vec![cell(30.0), cell(10.0)], vec![cell(80.0), cell(10.0)]];
    let (grid, boxes) = table::assemble(&rows, &[], false);

    // Column zero's box is the 80-wide cell from the second row, plus a padding either side.
    assert_eq!(boxes.columns, vec![100.0, 30.0]);

    // So column one's text starts past that box, in *both* rows, and each sits in from its edge.
    let first = table::PADDING_X;
    let second = 100.0 + table::PADDING_X;
    assert_eq!(xs(&grid, 0), vec![first, second]);
    assert_eq!(xs(&grid, 1), vec![first, second]);
}

/// The rules a table is drawn with: one edge per column boundary, and the outer two.
#[test]
fn a_column_edge_is_where_a_vertical_rule_goes() {
    let rows = vec![vec![cell(30.0), cell(50.0)]];
    let (_, boxes) = table::assemble(&rows, &[], false);

    assert_eq!(boxes.columns, vec![50.0, 70.0]);
    assert_eq!(
        boxes.column_edges(),
        vec![0.0, 50.0, 120.0],
        "two columns have three vertical rules, the outer two included"
    );
    assert_eq!(boxes.width(), 120.0);
}

/// **A cell's text sits inside its box.** Without the padding the border is drawn against the
/// glyphs, which is the difference between a table and a box round some words.
#[test]
fn text_sits_inside_the_cell_rather_than_on_its_border() {
    let rows = vec![vec![cell_sized(20.0, 16.0, 12.0)]];
    let (grid, boxes) = table::assemble(&rows, &[], false);

    assert_eq!(xs(&grid, 0), vec![table::PADDING_X]);
    assert_eq!(boxes.columns, vec![20.0 + table::PADDING_X * 2.0]);
    assert_eq!(
        grid.lines[0].height,
        16.0 + table::PADDING_Y * 2.0,
        "the row is its text plus a padding above and below"
    );
    assert_eq!(
        grid.lines[0].baseline,
        table::PADDING_Y + 12.0 - table::optical_lift(12.0),
        "the padding, then the ascent, less the lift that centres the ink (MDEDIT-154)"
    );
}

/// Cells of different heights sit on one baseline, or the row reads as a stagger.
#[test]
fn a_row_shares_one_baseline() {
    let rows = vec![vec![
        cell_sized(20.0, 16.0, 12.0),
        cell_sized(20.0, 24.0, 19.0),
    ]];
    let (grid, _) = table::assemble(&rows, &[], false);

    let line = &grid.lines[0];
    let baseline = table::PADDING_Y + 19.0 - table::optical_lift(19.0);
    assert_eq!(line.baseline, baseline, "the tallest cell sets it");
    assert_eq!(line.height, 24.0 + table::PADDING_Y * 2.0);
    assert!(
        line.glyphs.iter().all(|g| g.pos.y == baseline),
        "every glyph in the row sits on the row's baseline"
    );
}

/// **Rows stack down the block, and this shipped wrong to the first manual look.**
/// [`mdedit_text::LayoutLine::baseline`] is measured from the top of the *block*, and each cell is
/// laid out as a block of its own — so a row that takes its baseline straight from its cells gets
/// that cell's ascent, every row gets the same number, and the whole table draws as one overstruck
/// line. Every other test here used a single row and saw nothing.
#[test]
fn each_row_sits_below_the_one_before_it() {
    let rows = vec![
        vec![cell_sized(20.0, 16.0, 12.0)],
        vec![cell_sized(20.0, 24.0, 19.0)],
        vec![cell_sized(20.0, 16.0, 12.0)],
    ];
    let (grid, _) = table::assemble(&rows, &[], false);

    // Row boxes are 22, 30 and 22 tall — the text plus a padding either side — so each baseline is
    // the row's own ascent below everything above it.
    let pad = table::PADDING_Y;
    let baselines: Vec<f32> = grid.lines.iter().map(|line| line.baseline).collect();
    assert_eq!(
        baselines,
        vec![
            pad + 12.0 - table::optical_lift(12.0),
            22.0 + pad + 19.0 - table::optical_lift(19.0),
            52.0 + pad + 12.0 - table::optical_lift(12.0),
        ],
        "each row's own ascent, below the heights of the rows above it"
    );

    for (line, baseline) in grid.lines.iter().zip(&baselines) {
        assert!(
            line.glyphs.iter().all(|glyph| glyph.pos.y == *baseline),
            "a row's glyphs sit on that row's baseline, not the first row's"
        );
    }
}

/// **The bug this would otherwise ship with, silently.** A chunk whose bytes end in a newline gets a
/// trailing empty line from the text engine, and `Cached` drops the layout's last line to match. An
/// assembled layout without one therefore loses its **last table row** — from the height and from
/// the drawing both, with nothing to indicate it.
#[test]
fn a_table_ending_in_a_newline_keeps_a_line_for_it() {
    let rows = vec![vec![cell(20.0)], vec![cell(20.0)]];

    let (with, _) = table::assemble(&rows, &[], true);
    assert_eq!(
        with.lines.len(),
        3,
        "two rows and the empty line after them"
    );
    assert!(
        with.lines[2].glyphs.is_empty(),
        "the trailing line carries no glyphs"
    );

    let (without, _) = table::assemble(&rows, &[], false);
    assert_eq!(without.lines.len(), 2);
}

/// One line per table row, so a source line is still a visual row — which is what lets hit-testing,
/// caret movement and `row_selection` go on working unchanged over a grid.
#[test]
fn one_row_of_the_table_is_one_visual_line() {
    let rows = vec![vec![cell(20.0), cell(20.0)]; 4];
    let (grid, _) = table::assemble(&rows, &[], false);

    assert_eq!(grid.lines.len(), 4);
    for line in &grid.lines {
        assert_eq!(line.glyphs.len(), 2, "both cells are on the one line");
    }
}

/// Glyphs are pushed column by column, so the last one on a row is the rightmost. `Cached::new`
/// measures the pan clamp from exactly that assumption.
#[test]
fn the_last_glyph_on_a_row_is_the_rightmost() {
    let rows = vec![vec![cell(30.0), cell(50.0), cell(10.0)]];
    let (grid, _) = table::assemble(&rows, &[], false);

    let positions = xs(&grid, 0);
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "columns should be placed left to right: {positions:?}"
    );
}

/// A ragged table — a row with fewer cells than the header — places what it has and stops, rather
/// than panicking on the missing column.
#[test]
fn a_row_with_missing_cells_is_placed_and_not_a_panic() {
    let rows = vec![vec![cell(30.0), cell(30.0)], vec![cell(30.0)]];
    let (grid, _) = table::assemble(&rows, &[], false);

    assert_eq!(grid.lines.len(), 2);
    assert_eq!(xs(&grid, 1), vec![table::PADDING_X]);
}

#[test]
fn cell_width_is_the_right_edge_of_its_last_glyph() {
    assert_eq!(table::cell_width(&cell(42.0)), 42.0);
    assert_eq!(table::cell_width(&Layout::default()), 0.0);
}

/// **What the grid's row spans are still for** (MDEDIT-183, from the review of #199).
///
/// `a_click_below_the_header_lands_in_the_row_it_was_aimed_at` lost its control when `hit` started
/// mapping rows through the glyphs, because glyph sources get a *dropped* row right on their own.
/// `Chunk::row_span` reads `grid.rows`, and nothing was left that could tell it from the fallback —
/// a mutant returning `None` from it survived the whole suite.
///
/// A body row whose every cell is empty is the case that cannot be answered any other way: the row
/// has no glyphs at all, so the fallback calls it the line after the row above — which is the
/// *delimiter* line — and the caret has nowhere to go in a row the user can see.
#[test]
fn a_row_with_no_glyphs_at_all_still_owns_its_bytes() {
    let source = "| a | b |\n| --- | --- |\n|  |  |\n";
    let (cells, boxes, grid) = grid_of(source);
    let empty_row = cells[1][0].end();

    let chunk = hit::Chunk {
        layout: &grid,
        text: source,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&boxes),
    };
    let (row, _) = hit::place_of(&chunk, 2, empty_row, Affinity::Downstream)
        .expect("the empty row is a place");
    assert_eq!(row, 1, "the body row is visual row 1");

    // Without the spans there is nothing to find it by: the row draws no glyphs, so the fallback
    // takes it for the delimiter line, whose bytes are nowhere near these.
    let counted = hit::Chunk {
        grid: None,
        ..chunk
    };
    assert_ne!(
        hit::place_of(&counted, 2, empty_row, Affinity::Downstream).map(|(row, _)| row),
        Some(1),
        "this is the case only `grid.rows` can answer",
    );
}

// ---- fitting a table to the wrapping width (MDEDIT-224) ----

fn sum(widths: &[f32]) -> f32 {
    widths.iter().sum()
}

#[test]
fn a_table_that_fits_is_left_as_it_is() {
    let preferred = [100.0, 50.0];
    assert_eq!(
        table::fit_columns(&preferred, &[40.0, 10.0], 150.0),
        preferred
    );
    assert_eq!(
        table::fit_columns(&preferred, &[40.0, 10.0], 400.0),
        preferred
    );
}

/// The spare room goes in proportion to how much each column has to give up, which is not the same
/// as an equal share and not the same as in proportion to its width.
#[test]
fn spare_width_is_shared_in_proportion_to_preferred_less_minimum() {
    // Rooms 300 and 100; 40 of spare is shared 30 and 10.
    let fitted = table::fit_columns(&[320.0, 120.0], &[20.0, 20.0], 80.0);
    assert_eq!(fitted, vec![50.0, 30.0]);
}

#[test]
fn no_column_is_given_more_than_it_asked_for() {
    let preferred = [400.0, 12.0, 90.0];
    let minimum = [30.0, 12.0, 25.0];
    for available in [100.0, 200.0, 350.0, 450.0, 501.0] {
        let fitted = table::fit_columns(&preferred, &minimum, available);
        for ((got, wanted), least) in fitted.iter().zip(preferred).zip(minimum) {
            assert!(
                *got <= wanted + 0.001 && *got >= least - 0.001,
                "{got} outside {least}..={wanted} at {available}: {fitted:?}"
            );
        }
    }
}

#[test]
fn minimums_that_do_not_fit_are_what_comes_back() {
    let fitted = table::fit_columns(&[200.0, 200.0], &[90.0, 70.0], 100.0);
    assert_eq!(fitted, vec![90.0, 70.0]);
}

#[test]
fn the_fitted_columns_fill_the_room_when_the_minimums_fit() {
    let fitted = table::fit_columns(&[500.0, 40.0, 220.0], &[60.0, 40.0, 30.0], 300.0);
    assert!(
        (sum(&fitted) - 300.0).abs() < 0.01,
        "{fitted:?} should sum to 300"
    );
}

/// A cell of glyphs `advance` wide each, one per character of `text`, with spaces as glyphs — which
/// is what both engines hand back for them.
fn word_cell(text: &str) -> Layout {
    let glyphs = text
        .char_indices()
        .map(|(index, _)| PositionedGlyph {
            key: GlyphKey {
                font: FontId::new(0),
                glyph: GlyphId::new(1),
                size: FontSize::new(16.0),
            },
            pos: LayoutPos {
                x: f32::from(u16::try_from(index).unwrap()) * 8.0,
                y: 12.0,
            },
            advance: 8.0,
            source: span(index, index + 1),
        })
        .collect();
    Layout {
        lines: vec![LayoutLine {
            baseline: 12.0,
            height: 16.0,
            glyphs,
            rules: Vec::new(),
        }],
    }
}

/// The minimum is the longest word measured from the unwrapped layout, so it does not depend on how
/// an engine breaks a word that does not fit — DirectWrite breaks inside it.
#[test]
fn the_narrowest_a_cell_goes_is_its_longest_word() {
    let text = "ab longest c";
    assert_eq!(table::min_width(&word_cell(text), text), 7.0 * 8.0);
    assert_eq!(table::min_width(&word_cell("x"), "x"), 8.0);
    assert_eq!(table::min_width(&Layout::default(), ""), 0.0);
}

/// A cell that wrapped makes its row as tall as its tallest cell, and a shorter neighbour hangs from
/// the row's first baseline.
#[test]
fn a_row_is_as_tall_as_its_tallest_wrapped_cell() {
    let mut tall = cell(30.0);
    let mut second = tall.lines[0].clone();
    second.baseline += 16.0;
    for glyph in &mut second.glyphs {
        glyph.pos.y += 16.0;
    }
    tall.lines.push(second);
    let rows = vec![vec![cell(20.0), cell(30.0)], vec![cell(20.0), tall]];
    let (layout, grid) = table::assemble_fitted(&rows, &[], false, &[20.0, 30.0]);

    assert_eq!(layout.lines[1].height, 16.0 * 2.0 + table::PADDING_Y * 2.0);
    assert_eq!(layout.lines[0].height, 16.0 + table::PADDING_Y * 2.0);
    assert_eq!(grid.columns, vec![20.0 + 20.0, 30.0 + 20.0]);
    let ys: Vec<f32> = layout.lines[1].glyphs.iter().map(|g| g.pos.y).collect();
    assert_eq!(ys[0], ys[1], "the short cell shares the first baseline");
    assert_eq!(ys[2] - ys[1], 16.0, "the second line sits a line below");
}

/// A click on a wrapped cell's second visual line lands on a glyph of that line, by `y` and then `x`.
#[test]
fn a_click_picks_the_visual_line_of_a_wrapped_cell_by_y() {
    let source = "| a | b |\n| --- | --- |\n| c | d e |\n";
    let doc = Document::from(source);
    let cells = table::cells(&doc, span(0, source.len()));
    let first = cells[1][1];
    let mut wrapped = cell(16.0);
    let mut second = wrapped.lines[0].clone();
    second.baseline += 16.0;
    for glyph in &mut second.glyphs {
        glyph.pos.y += 16.0;
        glyph.source = span(first.start().get() + 2, first.start().get() + 3);
    }
    wrapped.lines[0].glyphs[0].source = span(first.start().get(), first.start().get() + 1);
    wrapped.lines.push(second);
    let rows = vec![
        vec![cell_from(cells[0][0], 8.0), cell_from(cells[0][1], 8.0)],
        vec![cell_from(cells[1][0], 8.0), wrapped],
    ];
    let (layout, grid) = table::assemble_fitted(&rows, &cells, true, &[8.0, 16.0]);
    let chunk = hit::Chunk {
        layout: &layout,
        text: source,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&grid),
    };
    let x = grid.text_left(1) + 2.0;
    let lines = &layout.lines[1];
    let top = layout.lines[0].height;
    let (on_first, _) = hit::offset_at(&chunk, 3, top + 8.0, x);
    let (on_second, _) = hit::offset_at(&chunk, 3, lines.height + top - 4.0, x);
    assert_eq!(on_first, first.start());
    assert_eq!(on_second.get(), first.start().get() + 2);
}

/// The cap holds on any input: a minimum measured wider than the column's own preferred width is
/// clamped to it, so no column is ever handed more than it asked for.
#[test]
fn a_minimum_above_preferred_is_clamped_to_it() {
    let fitted = table::fit_columns(&[50.0, 200.0], &[80.0, 10.0], 100.0);
    assert!(fitted[0] <= 50.0, "{fitted:?}");
    assert!((sum(&fitted) - 100.0).abs() < 0.01, "{fitted:?}");
}

/// A no-break space is not a break for the engine, so it is not one for the minimum.
#[test]
fn a_no_break_space_does_not_end_a_word() {
    let text = "ab\u{a0}cd e";
    let cell = Layout {
        lines: vec![LayoutLine {
            baseline: 12.0,
            height: 16.0,
            glyphs: text
                .char_indices()
                .map(|(i, c)| {
                    let mut g = word_cell("x").lines[0].glyphs[0];
                    g.pos.x = f32::from(u16::try_from(i).unwrap()) * 8.0;
                    g.source = span(i, i + c.len_utf8());
                    g
                })
                .collect(),
            rules: Vec::new(),
        }],
    };
    assert_eq!(table::min_width(&cell, text), 6.0 * 8.0);
}

/// A click past the end of a wrapped line that ends in a multi-character cluster lands after the
/// whole cluster, not inside it. The glyph carries a real three-byte span, as the stub's and
/// parley's do, so the character's own length alone would stop after the `e`.
#[test]
fn a_click_past_a_line_ending_in_a_cluster_lands_after_the_cluster() {
    let source = "| a | b |\n| --- | --- |\n| c | e\u{301} f |\n";
    let doc = Document::from(source);
    let cells = table::cells(&doc, span(0, source.len()));
    let first = cells[1][1].start().get() + source[cells[1][1].start().get()..].find('e').unwrap();
    let mut wrapped = cell(16.0);
    let mut second = wrapped.lines[0].clone();
    second.baseline += 16.0;
    for glyph in &mut second.glyphs {
        glyph.pos.y += 16.0;
        glyph.source = span(first + 4, first + 5);
    }
    wrapped.lines[0].glyphs[0].source = span(first, first + 3);
    wrapped.lines.push(second);
    let rows = vec![
        vec![cell_from(cells[0][0], 8.0), cell_from(cells[0][1], 8.0)],
        vec![cell_from(cells[1][0], 8.0), wrapped],
    ];
    let (layout, grid) = table::assemble_fitted(&rows, &cells, true, &[8.0, 16.0]);
    let chunk = hit::Chunk {
        layout: &layout,
        text: source,
        start: ByteOffset::ZERO,
        base: ByteOffset::ZERO,
        grid: Some(&grid),
    };
    let y = layout.lines[0].height + 8.0;
    let (at, _) = hit::offset_at(&chunk, 3, y, grid.text_left(1) + 500.0);
    assert_eq!(at.get(), first + 3);
}

// ---- a cell wrapped onto three visual lines, in a chunk that does not start at zero (MDEDIT-224) ----

const LEAD: &str = "intro\n\n";
const WRAPPED: &str = "ab cd ef";
const LINE_STARTS: [usize; 3] = [0, 3, 6];
const PITCH: f32 = 16.0;

struct Wrapped {
    source: String,
    layout: Layout,
    grid: table::Grid,
    /// Where the table starts, which is also where the chunk and its layout are based.
    start: usize,
    /// Where `WRAPPED` starts in the document.
    text: usize,
    cell_end: usize,
}

impl Wrapped {
    /// `real_spans` gives each glyph the byte it covers, as the stub does; without it every source is
    /// an empty span at the character's start, as DirectWrite's are.
    fn new(real_spans: bool) -> Self {
        Self::beside(real_spans, None)
    }

    /// With `neighbour` set, the first column's cell wraps too, its second line that far off the
    /// wrapped cell's — as when one cell holds a run in a different font.
    fn beside(real_spans: bool, neighbour: Option<f32>) -> Self {
        let source = format!("{LEAD}| a | b |\n| --- | --- |\n| c | {WRAPPED} |\n");
        let start = LEAD.len();
        let doc = Document::from(source.as_str());
        let cells = table::cells(&doc, span(start, source.len()));
        let text = source.find(WRAPPED).unwrap();
        let glyph = |at: usize, line: usize, column: usize| PositionedGlyph {
            key: GlyphKey {
                font: FontId::new(0),
                glyph: GlyphId::new(1),
                size: FontSize::new(16.0),
            },
            pos: LayoutPos {
                x: f32::from(u16::try_from(column).unwrap()) * 8.0,
                y: 12.0 + PITCH * f32::from(u16::try_from(line).unwrap()),
            },
            advance: 8.0,
            source: span(at, if real_spans { at + 1 } else { at }),
        };
        let mut wrapped = Layout::default();
        for (line, from) in LINE_STARTS.iter().enumerate() {
            let to = LINE_STARTS.get(line + 1).copied().unwrap_or(WRAPPED.len());
            wrapped.lines.push(LayoutLine {
                baseline: 12.0 + PITCH * f32::from(u16::try_from(line).unwrap()),
                height: PITCH,
                glyphs: (*from..to)
                    .map(|i| glyph(text + i, line, i - from))
                    .collect(),
                rules: Vec::new(),
            });
        }
        let mut first = cell_from(cells[1][0], 8.0);
        if let Some(skew) = neighbour {
            let mut second = first.lines[0].clone();
            second.baseline += PITCH + skew;
            for glyph in &mut second.glyphs {
                glyph.pos.y += PITCH + skew;
            }
            first.lines.push(second);
        }
        let rows = vec![
            vec![cell_from(cells[0][0], 8.0), cell_from(cells[0][1], 8.0)],
            vec![first, wrapped],
        ];
        let (layout, grid) = table::assemble_fitted(&rows, &cells, true, &[8.0, 24.0]);
        Self {
            cell_end: cells[1][1].end().get(),
            source,
            layout,
            grid,
            start,
            text,
        }
    }

    fn chunk(&self) -> hit::Chunk<'_> {
        hit::Chunk {
            layout: &self.layout,
            text: &self.source[self.start..],
            start: ByteOffset::new(self.start),
            base: ByteOffset::new(self.start),
            grid: Some(&self.grid),
        }
    }

    /// The baseline of each visual line of the wrapped cell, read from the layout.
    fn baselines(&self) -> Vec<f32> {
        let mut ys: Vec<f32> = self.layout.lines[1]
            .glyphs
            .iter()
            .filter(|g| g.source.start().get() >= self.text)
            .map(|g| g.pos.y)
            .collect();
        ys.dedup();
        ys
    }

    fn click(&self, y: f32, x: f32) -> usize {
        hit::offset_at(&self.chunk(), 3, y, x).0.get()
    }
}

/// A click picks the line whose box it is in: line `k` owns everything from four fifths of a pitch
/// above its baseline, and not a hair less.
#[test]
fn the_boundary_between_two_wrapped_lines_is_where_the_lower_box_begins() {
    for real in [true, false] {
        let w = Wrapped::new(real);
        let ys = w.baselines();
        assert_eq!(ys.len(), 3);
        let x = w.grid.text_left(1) + 1.0;
        assert_eq!(w.click(ys[0] - 10.0, x), w.text, "above the first line");
        for k in 1..3 {
            let top = ys[k] - 0.8 * (ys[k] - ys[k - 1]);
            assert_eq!(
                w.click(top + 0.01, x),
                w.text + LINE_STARTS[k],
                "just in {k}"
            );
            assert_eq!(
                w.click(top - 0.01, x),
                w.text + LINE_STARTS[k - 1],
                "just above {k}"
            );
        }
        assert_eq!(
            w.click(ys[2] + 4.0, x),
            w.text + LINE_STARTS[2],
            "below the last"
        );
    }
}

/// Past the end of a line that is not the cell's last, the caret goes after its last word — before
/// the space the wrap fell on — and past the end of the last line it goes to the end of the cell.
#[test]
fn a_click_past_a_wrapped_line_lands_after_its_last_word() {
    for real in [true, false] {
        let w = Wrapped::new(real);
        let ys = w.baselines();
        let x = w.grid.text_left(1) + 500.0;
        assert_eq!(w.click(ys[0], x), w.text + 2, "after `ab`, real={real}");
        assert_eq!(w.click(ys[1], x), w.text + 5, "after `cd`, real={real}");
        assert_eq!(
            w.click(ys[2], x),
            w.cell_end,
            "end of the cell, real={real}"
        );
    }
}

/// The caret is as tall as one line and its padding, and sits as far below the row's top as its
/// line does.
#[test]
fn the_caret_band_is_the_line_the_offset_is_on() {
    let w = Wrapped::new(true);
    let ys = w.baselines();
    let row_baseline = w.layout.lines[1].baseline;
    let pitch = (ys[1] - ys[0]).min(ys[2] - ys[1]);
    for (k, from) in LINE_STARTS.iter().enumerate() {
        let band = hit::caret_band(&w.chunk(), 1, ByteOffset::new(w.text + from)).unwrap();
        assert_eq!(band.0, ys[k] - row_baseline, "line {k}");
        assert_eq!(band.1, pitch + table::PADDING_Y * 2.0, "line {k}");
    }
    assert!((pitch - PITCH).abs() < 0.01);
    assert_eq!(
        hit::caret_band(&w.chunk(), 0, ByteOffset::new(w.start + 2)),
        None,
        "a row that did not wrap has no band"
    );
}

/// The caret's height is its own cell's line pitch, whatever the cell beside it does. Here the first
/// column's second line sits 0.3 px from the wrapped cell's, and a pitch taken across the whole row
/// would be that sliver.
#[test]
fn the_caret_band_ignores_the_lines_of_other_cells() {
    let w = Wrapped::beside(true, Some(0.3));
    let ys = w.baselines();
    let pitch = (ys[1] - ys[0]).min(ys[2] - ys[1]);
    let band = hit::caret_band(&w.chunk(), 1, ByteOffset::new(w.text + LINE_STARTS[1])).unwrap();
    assert_eq!(band.1, pitch + table::PADDING_Y * 2.0);
    assert!(band.1 > PITCH);
}
