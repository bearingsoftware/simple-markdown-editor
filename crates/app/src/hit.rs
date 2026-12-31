//! Going the other way: from a place on screen to a byte in the buffer.
//!
//! Everything else in the renderer maps bytes to pixels. Clicking, and moving the caret up or down,
//! need the inverse — and it is not simply the reverse lookup, because a point can land where there
//! is no text at all: past the end of a short line, on a blank line, below the last paragraph. Every
//! one of those has to resolve to a byte anyway, or the click does nothing and the editor feels
//! broken.
//!
//! Works on **visual** lines, not source lines. A wrapped paragraph is one source line and several
//! visual ones, and pressing Down in the middle of it must move to the next row of the same
//! paragraph rather than skipping to the next paragraph.
//!
//! No GPU or window types. The caller supplies a laid-out chunk and a point inside it; this decides
//! which byte that is.

use mdedit_offsets::{Affinity, ByteOffset};
use mdedit_text::Layout;

use crate::table::Grid;

/// A laid-out chunk, and where its text sits in the buffer.
#[derive(Debug, Clone, Copy)]
pub struct Chunk<'a> {
    /// The chunk's layout.
    pub layout: &'a Layout,
    /// The chunk's text, as it is in the buffer now.
    pub text: &'a str,
    /// Where the chunk starts in the buffer.
    pub start: ByteOffset,
    /// Where the chunk started when it was laid out, which is not the same thing: an identical
    /// chunk elsewhere in the document reuses the layout, and the glyphs still carry the offsets
    /// they were laid out with.
    pub base: ByteOffset,
    /// The boxes this chunk was laid out as, when it is a table (MDEDIT-126, MDEDIT-128).
    ///
    /// `None` for the ordinary case, where a row is a source line or part of a wrapped one, and a
    /// glyph is the only thing a point can address. A grid needs it twice over:
    ///
    /// - it is the one layout that **drops** a source line — the delimiter row draws as nothing — so
    ///   row 1 is source line 2 and counting newlines finds the wrong bytes;
    /// - **an empty cell has no glyphs**, so walking them cannot find it at all. A column comes from
    ///   the boxes, and the answer comes from the cell that column names.
    ///
    /// Spans are in the same space as a glyph's `source`, so [`base`](Self::base) rebases them.
    pub grid: Option<&'a Grid>,
}

impl Chunk<'_> {
    /// A glyph's source offset, moved to where this chunk actually is.
    fn rebase(&self, offset: ByteOffset) -> ByteOffset {
        ByteOffset::new(self.start.get() + offset.get().saturating_sub(self.base.get()))
    }

    /// The bytes of visual line `row` when the layout carries its own mapping, as offsets into
    /// [`text`](Self::text).
    fn row_span(&self, row: usize) -> Option<(usize, usize)> {
        let span = self.grid?.rows.get(row)?;
        let at = |offset: ByteOffset| {
            offset
                .get()
                .saturating_sub(self.base.get())
                .min(self.text.len())
        };
        Some((at(span.start()), at(span.end())))
    }

    /// Every source line in [`text`](Self::text), as `(start, end)` with the line ending excluded:
    /// both bytes of a `\r\n` (MDEDIT-244).
    fn line_spans(&self) -> Vec<(usize, usize)> {
        let mut spans = Vec::new();
        let mut start = 0;
        let bytes = self.text.as_bytes();
        for index in (0..bytes.len()).filter(|&index| crate::blocks::ends_line(bytes, index)) {
            let crlf = bytes[index] == b'\n' && bytes[..index].ends_with(b"\r");
            spans.push((start, index - usize::from(crlf)));
            start = index + 1;
        }
        spans.push((start, self.text.len()));
        spans
    }

    /// Where a row's first glyph came from, as an offset into [`text`](Self::text).
    fn glyph_start(&self, row: usize) -> Option<usize> {
        let glyph = self.layout.lines.get(row)?.glyphs.first()?;
        Some(
            glyph
                .source
                .start()
                .get()
                .saturating_sub(self.base.get())
                .min(self.text.len()),
        )
    }

    /// The bytes each visual row covers, as offsets into [`text`](Self::text) (MDEDIT-183).
    ///
    /// # Why this is not newline counting
    ///
    /// It was, and the argument was that wrapping only ever *adds* rows. It does — but it adds them
    /// **in the middle**. In `- long…\n- next\n` where the first item wraps to nine rows, `next` is
    /// row 9, and counting newlines made row 1 its answer: the caret for every line after a wrap was
    /// drawn as many rows too high as the wrap had added, and in a wrapped paragraph — one source
    /// line, several rows — row 0 answered for all of it.
    ///
    /// So the mapping comes from the layout, which is the only thing that knows where the breaks
    /// fell. **A row with glyphs knows its line from its first glyph's source**; a row with none is
    /// the line after the row above it, which is the rule `Editor::line_of_row` already uses to
    /// decide what a glyph-less row is for. MDEDIT-126 solved the mirror image of this — a grid
    /// *drops* a row — by handing over its own spans, and [`row_span`](Self::row_span) stays the
    /// override it was.
    ///
    /// # Where a row begins and ends
    ///
    /// The **first** row of a source line starts at that line's first byte, so a caret in a
    /// concealed marker still belongs to the row the marker was dropped from. The **last** row of a
    /// source line ends at that line's last byte, so a caret at the end of the line belongs there
    /// rather than nowhere. The boundaries in between are where the wrap put them: a continuation
    /// row starts at its own first glyph.
    pub(crate) fn row_bytes(&self) -> Vec<(usize, usize)> {
        let rows = self.layout.lines.len();
        let lines = self.line_spans();
        let last_line = lines.len().saturating_sub(1);

        // Each row's first glyph, taken once. Asked twice per row otherwise — a row needs its own
        // and its successor's — and each ask walks into the layout.
        let starts: Vec<Option<usize>> = (0..rows).map(|row| self.glyph_start(row)).collect();

        // Which source line each row belongs to.
        let mut line_of: Vec<usize> = Vec::with_capacity(rows);
        for start in &starts {
            let line = match *start {
                Some(at) => lines.partition_point(|(_, end)| *end < at),
                // A row with no glyphs is a blank source line, and blank lines do not wrap — so it
                // is the line after the one above it. Row 0 is the chunk's own first line.
                None => line_of.last().map_or(0, |previous| previous + 1),
            };
            line_of.push(line.min(last_line));
        }

        (0..rows)
            .map(|row| {
                if let Some(span) = self.row_span(row) {
                    return span;
                }
                let line = line_of[row];
                let (line_start, line_end) = lines[line];
                let first_of_line = row == 0 || line_of[row - 1] != line;
                let last_of_line = row + 1 >= rows || line_of[row + 1] != line;
                let start = if first_of_line {
                    line_start
                } else {
                    starts[row].unwrap_or(line_start)
                };
                let end = if last_of_line {
                    line_end
                } else {
                    starts[row + 1].unwrap_or(line_end)
                };
                (start, end.max(start))
            })
            .collect()
    }

    /// Where visual line `row` ends, not counting its newline.
    ///
    /// Builds the whole row map to read one row of it, which is deliberate: the alternative is a
    /// second implementation of the rule for one row, and three copies of this rule is what
    /// MDEDIT-183 was. It is reached once per click that lands past a row's last glyph, where a map
    /// of the one chunk under the pointer is not worth avoiding. **The draw path does not come
    /// through here** — `draw_chunks` builds the map once per chunk and hands it down on `Row`.
    fn line_end(&self, row: usize) -> usize {
        self.row_bytes()
            .get(row)
            .map_or(self.text.len(), |&(_, end)| end)
    }
}

/// How many visual lines a laid-out chunk has.
#[must_use]
pub fn rows(chunk: &Chunk<'_>, drawn: usize) -> usize {
    chunk.layout.lines.len().min(drawn)
}

/// Which visual line a point falls on, given the chunk's own coordinates.
///
/// Clamped: above the first line is the first line, below the last is the last. A click in the
/// margin below the text still has to put the caret somewhere.
#[must_use]
pub fn row_at(chunk: &Chunk<'_>, drawn: usize, y: f32) -> usize {
    let rows = rows(chunk, drawn);
    let mut top = 0.0;
    for (index, line) in chunk.layout.lines.iter().take(rows).enumerate() {
        if y < top + line.height {
            return index;
        }
        top += line.height;
    }
    rows.saturating_sub(1)
}

/// The byte a point addresses, in buffer coordinates, and which row addressed it.
///
/// `y` is measured from the top of the chunk and `x` from its left edge, both in
/// device-independent pixels.
///
/// **The [`Affinity`] is the whole reason this returns a pair** (MDEDIT-188). A click in the empty
/// space right of a wrapped row resolves to the byte where the wrap fell, which is also the first
/// byte of the continuation — so the offset alone would have the caret drawn a row below the row
/// that was clicked. A point knows which row it was on; nothing downstream of here does.
#[must_use]
pub fn offset_at(chunk: &Chunk<'_>, drawn: usize, y: f32, x: f32) -> (ByteOffset, Affinity) {
    let row = row_at(chunk, drawn, y);
    let offset = offset_in_row_at(chunk, row, x, Some(y));
    (offset, affinity_in_row(chunk, row, offset))
}

/// Whether a caret put at `offset` by a gesture on `row` belongs to that row rather than the next.
///
/// [`Upstream`](Affinity::Upstream) exactly when **the next drawn row also starts at this offset**,
/// which is precisely a soft wrap, and is the only place the question has two answers:
///
/// - at a hard line ending the newline sits between the two rows' bytes, so the next row starts one
///   byte *past* the furthest this row can reach;
/// - anywhere inside a row's text the next row starts later still.
///
/// One test, not two, and the reason is worth stating because "the offset is where this row ends"
/// looks like a second condition and is not: [`offset_in_row`] can only answer with a byte of the
/// row it was asked about — a glyph on it, or that row's own end — so an offset the *next* row also
/// starts at can only be this row's last. Asserting it as well would be a condition that cannot
/// fail, which is to say a line no test can ever hold to account.
///
/// So everywhere the distinction is meaningless this says `Downstream`, and the caret is drawn where
/// it was drawn before any of this existed.
///
/// # The laid-out rows, not the drawn ones
///
/// This asks [`row_bytes`](Chunk::row_bytes) about `row + 1` even when `row` is the **last row being
/// drawn**, and that is deliberate. An affinity records what a gesture meant — "past the end of this
/// row" — and it is stored on the selection, outliving the frame that produced it. A later frame
/// that draws more rows should honour it. Clamping to the drawn count here would make the record
/// depend on how much of the chunk happened to be on screen when the click landed.
///
/// It costs nothing either way in the present frame: [`place_of`] only considers drawn rows, and no
/// row before this one can hold this offset, so `Upstream` and `Downstream` pick the same row while
/// the next one is undrawn. A guard for it was written first and then removed — it was a branch no
/// test could ever red, which is the definition of a line that should not be there.
fn affinity_in_row(chunk: &Chunk<'_>, row: usize, offset: ByteOffset) -> Affinity {
    let next_starts_here = chunk
        .row_bytes()
        .get(row + 1)
        .is_some_and(|&(start, _)| chunk.start.get() + start == offset.get());
    if next_starts_here {
        Affinity::Upstream
    } else {
        Affinity::Downstream
    }
}

/// The byte at `x` on visual line `row`.
///
/// Nearest boundary rather than the glyph under the pointer: clicking the left half of a character
/// puts the caret before it and the right half after it, which is what every editor does and what
/// makes clicking between two letters possible at all.
#[must_use]
pub fn offset_in_row(chunk: &Chunk<'_>, row: usize, x: f32) -> ByteOffset {
    offset_in_row_at(chunk, row, x, None)
}

/// [`offset_in_row`], knowing how far down the chunk the point was (MDEDIT-224).
///
/// **A grid row is one [`LayoutLine`] that can hold several visual lines**, once a cell wraps: its
/// glyphs sit at more than one baseline. `y` — measured from the top of the chunk, like the glyphs'
/// own — picks the visual line within the cell whose baseline is nearest, and `x` the glyph on it.
/// A row that did not wrap has one baseline per cell, so this answers as it always did. `None` takes
/// the cell's first line.
fn offset_in_row_at(chunk: &Chunk<'_>, row: usize, x: f32, y: Option<f32>) -> ByteOffset {
    let Some(line) = chunk.layout.lines.get(row) else {
        return chunk.start;
    };

    // **A grid resolves the column first.** Walking glyphs cannot find an empty cell — it has none —
    // and would carry a click past it into whichever column has text next. Every pixel of the table
    // belongs to a column, so the column is what a point addresses and the glyphs within it decide
    // only where in the cell the caret goes.
    if let Some(grid) = chunk.grid
        && let Some(cell) = grid.cells.get(row).and_then(|cells| {
            let column = grid.column_at(x);
            cells.get(column.min(cells.len().saturating_sub(1)))
        })
    {
        let inside = |glyph: &&mdedit_text::PositionedGlyph| {
            glyph.source.start().get() >= cell.start().get()
                && glyph.source.start().get() < cell.end().get()
        };
        let baselines = cell_baselines(line, *cell);
        // **By line box, not nearest baseline.** A box reaches about four fifths of a pitch above
        // its baseline, so the top of line N+1 is nearer baseline N and must still be line N+1. The
        // pitch is read from the cell's own baselines, so a row with an empty cell or mixed sizes
        // has no ascent to get wrong.
        let owns = |index: usize| {
            index == 0
                || y.is_some_and(|y| {
                    y >= baselines[index] - 0.8 * (baselines[index] - baselines[index - 1])
                })
        };
        let baseline = (0..baselines.len())
            .rev()
            .find(|&index| owns(index))
            .map(|index| baselines[index]);
        let on_line = |glyph: &&mdedit_text::PositionedGlyph| {
            baseline.is_some_and(|baseline| glyph.pos.y.total_cmp(&baseline).is_eq())
        };
        let mut last_here = None;
        for glyph in line.glyphs.iter().filter(inside).filter(on_line) {
            if x < glyph.pos.x + glyph.advance / 2.0 {
                return chunk.rebase(glyph.source.start());
            }
            last_here = Some(glyph);
        }
        // Past the end of a visual line that is not the cell's last: the caret goes after its last
        // word, not past the space the wrap fell on, which would be the next line's first byte and
        // draw the caret there.
        if let Some(glyph) = last_here
            && line
                .glyphs
                .iter()
                .filter(inside)
                .any(|later| later.pos.y > glyph.pos.y)
        {
            let word_end =
                line.glyphs
                    .iter()
                    .filter(inside)
                    .filter(on_line)
                    .rev()
                    .find(|glyph| {
                        let from = chunk.rebase(glyph.source.start()).get() - chunk.start.get();
                        !chunk.text.get(from..).is_some_and(|rest| {
                            rest.chars().next().is_some_and(char::is_whitespace)
                        })
                    })
                    .unwrap_or(glyph);
            // DirectWrite's sources are empty spans at the start, so the character's own length is the
            // floor; an engine with real spans may cover a whole cluster, which is then the end.
            let start = chunk.rebase(word_end.source.start());
            let from = start.get() - chunk.start.get();
            let width = chunk
                .text
                .get(from..)
                .and_then(|rest| rest.chars().next())
                .map_or(0, char::len_utf8);
            return chunk
                .rebase(word_end.source.end())
                .max(ByteOffset::new(start.get() + width));
        }
        // Past this cell's last glyph, or a cell with none at all — a freshly inserted one. The
        // caret goes to the end of the cell's own text, which is where typing appends.
        return chunk.rebase(cell.end());
    }

    for glyph in &line.glyphs {
        if x < glyph.pos.x + glyph.advance / 2.0 {
            return chunk.rebase(glyph.source.start());
        }
    }

    // Past the last glyph, or a line with no glyphs at all — a blank one. Either way the answer is
    // the end of that line's text, which the layout cannot give us and the text can.
    ByteOffset::new(chunk.start.get() + chunk.line_end(row))
}

/// Where the drawn stand-in under a point came from: the start of the marker it substitutes for.
///
/// A substitute's glyphs carry an empty source at the start of what they stand for
/// (`StyledRun::substituted`), so this is how a click finds the construct a task's box belongs to
/// (MDEDIT-142). **Under the glyph, not the nearest boundary** — a box is pressed, not placed between —
/// and on a row the point is really on: [`row_at`] clamps a point below the text to the last row,
/// which would tick a box at the end of a file from a click in the space beneath it.
#[must_use]
pub fn substitute_at(chunk: &Chunk<'_>, drawn: usize, y: f32, x: f32) -> Option<ByteOffset> {
    let mut top = 0.0;
    let line = chunk
        .layout
        .lines
        .iter()
        .take(rows(chunk, drawn))
        .find(|line| {
            let on = (top..top + line.height).contains(&y);
            top += line.height;
            on
        })?;
    line.glyphs
        .iter()
        .find(|glyph| {
            glyph.source.is_empty() && glyph.pos.x <= x && x < glyph.pos.x + glyph.advance
        })
        .map(|glyph| chunk.rebase(glyph.source.start()))
}

/// Where `offset` sits: which visual line, and how far along it.
///
/// The `x` is what a caller moving up or down should aim for on the next line.
///
/// # Which row, when two of them hold the byte
///
/// Wherever a line soft-wrapped, the end of one row and the start of its continuation are the same
/// offset, so two rows answer and `affinity` picks. MDEDIT-183 had no affinity to consult and always
/// took the **later** row, because the alternative made Up skip a row — Up onto a wrapped row aims
/// at that row's left edge, which *is* the boundary, so preferring the earlier row sent the caret a
/// row further than it asked for. That is still what [`Affinity::Downstream`] does, and it is still
/// the default; MDEDIT-188 adds the other answer for the gestures that can tell, which is a click or
/// drag past a row's last glyph.
///
/// Hard line ends are unaffected whatever the affinity: a line's last byte and the next line's first
/// are separated by the newline, so only one row holds each.
#[must_use]
pub fn place_of(
    chunk: &Chunk<'_>,
    drawn: usize,
    offset: ByteOffset,
    affinity: Affinity,
) -> Option<(usize, f32)> {
    let rows = rows(chunk, drawn);
    let bytes = chunk.row_bytes();
    let holds = |row: usize| {
        let (from, to) = bytes.get(row).copied().unwrap_or((0, chunk.text.len()));
        let start = chunk.start.get() + from;
        let end = chunk.start.get() + to;
        (start..=end).contains(&offset.get())
    };
    let row = match affinity {
        Affinity::Upstream => (0..rows).find(|&row| holds(row)),
        Affinity::Downstream => (0..rows).rev().find(|&row| holds(row)),
    }?;

    {
        let line = chunk.layout.lines.get(row)?;
        let x = line
            .glyphs
            .iter()
            .find(|glyph| chunk.rebase(glyph.source.start()) >= offset)
            .map_or_else(
                || {
                    line.glyphs
                        .last()
                        .map_or(0.0, |glyph| glyph.pos.x + glyph.advance)
                },
                |glyph| glyph.pos.x,
            );
        // **An empty cell has no glyph to hang the caret on**, and the fallbacks above would put it
        // at the end of the row or against the table's left edge — both of them somewhere the caret
        // is not. The cell's own box says where it goes.
        if let Some(grid) = chunk.grid
            && let Some((cell_row, column)) = grid.cell_of(ByteOffset::new(
                chunk.base.get() + offset.get().saturating_sub(chunk.start.get()),
            ))
        {
            let cell = grid.cells[cell_row][column];
            let empty = !line.glyphs.iter().any(|glyph| {
                glyph.source.start().get() >= cell.start().get()
                    && glyph.source.start().get() < cell.end().get()
            });
            if cell_row == row && empty {
                return Some((row, grid.text_left(column)));
            }
        }
        Some((row, x))
    }
}

/// Whether a glyph is laid out from `cell`'s own text.
fn in_cell(glyph: &mdedit_text::PositionedGlyph, cell: mdedit_offsets::ByteSpan) -> bool {
    (cell.start().get()..cell.end().get()).contains(&glyph.source.start().get())
}

/// A grid cell's visual lines, as the baseline of each from top to bottom (MDEDIT-224).
///
/// Glyphs on one visual line share one `y` exactly, so equal means the same line. **One helper for
/// every question about a wrapped cell** — the caret's band, Up and Down, a selection's bands — so
/// they cannot disagree about where a line is.
fn cell_baselines(line: &mdedit_text::LayoutLine, cell: mdedit_offsets::ByteSpan) -> Vec<f32> {
    let mut baselines: Vec<f32> = line
        .glyphs
        .iter()
        .filter(|glyph| in_cell(glyph, cell))
        .map(|glyph| glyph.pos.y)
        .collect();
    baselines.sort_by(f32::total_cmp);
    baselines.dedup();
    baselines
}

/// The distance between a cell's neighbouring baselines, which is what a visual line is tall.
fn baseline_pitch(baselines: &[f32]) -> Option<f32> {
    baselines
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .min_by(f32::total_cmp)
}

/// Where the caret sits among its own cell's visual lines, once the cell has wrapped.
struct CaretLine {
    /// Which of the cell's lines, counting from the top.
    index: usize,
    /// How many lines the cell has.
    count: usize,
    pitch: f32,
    /// The caret glyph's baseline.
    y: f32,
    /// The row's own first baseline.
    row_baseline: f32,
}

/// **The caret's own cell, not the row.** Another cell's lines can sit a fraction of a pixel off this
/// one's when its font differs, and a pitch measured across both would be a sliver. `None` when the
/// cell has a single line, which is every cell that did not wrap. The glyph asked is the one
/// [`place_of`] takes its `x` from, so the caret's column and its line cannot disagree.
fn caret_line_of(chunk: &Chunk<'_>, row: usize, offset: ByteOffset) -> Option<CaretLine> {
    let grid = chunk.grid?;
    let line = chunk.layout.lines.get(row)?;
    let (cell_row, column) = grid.cell_of(ByteOffset::new(
        chunk.base.get() + offset.get().saturating_sub(chunk.start.get()),
    ))?;
    let cell = *grid.cells.get(cell_row)?.get(column)?;
    let baselines = cell_baselines(line, cell);
    let pitch = baseline_pitch(&baselines)?;
    let mut own = line.glyphs.iter().filter(|glyph| in_cell(glyph, cell));
    let glyph = own
        .clone()
        .find(|glyph| chunk.rebase(glyph.source.start()) >= offset)
        .or_else(|| own.next_back())?;
    let index = baselines
        .iter()
        .position(|baseline| baseline.total_cmp(&glyph.pos.y).is_eq())?;
    Some(CaretLine {
        index,
        count: baselines.len(),
        pitch,
        y: glyph.pos.y,
        row_baseline: line.baseline,
    })
}

/// Which slice of a grid row the caret occupies, once a cell has wrapped (MDEDIT-224): how far below
/// the row's top it starts, and how tall it is.
///
/// `None` when the row has a single baseline — which is every row that did not wrap — and the caret
/// then spans the row, as it always did. A visual line is one baseline pitch plus the row's padding
/// on each side, which for the first line is the row's own top.
#[must_use]
pub fn caret_band(chunk: &Chunk<'_>, row: usize, offset: ByteOffset) -> Option<(f32, f32)> {
    let at = caret_line_of(chunk, row, offset)?;
    Some((
        at.y - at.row_baseline,
        at.pitch + crate::table::PADDING_Y * 2.0,
    ))
}

/// Where Up or Down from `offset` goes while it is still inside the caret's cell (MDEDIT-225): the
/// middle of the neighbouring visual line, measured from the row's top.
///
/// `None` when the caret is on the cell's first line going up, on its last going down, or in a cell
/// that did not wrap — and the caller then leaves the row exactly as it always did. **The cell's own
/// last line, not the row's**: a cell shorter than the tallest in its row has nothing under its last
/// line but empty padding, and Down from it belongs in the next table row. The middle rather than
/// the edge, because the edge between two lines is nearer one baseline than the other by a fraction
/// that depends on the font.
#[must_use]
pub fn neighbour_line(
    chunk: &Chunk<'_>,
    row: usize,
    offset: ByteOffset,
    down: bool,
) -> Option<f32> {
    let at = caret_line_of(chunk, row, offset)?;
    let target = if down {
        (at.index + 1 < at.count).then_some(at.index + 1)?
    } else {
        at.index.checked_sub(1)?
    };
    #[allow(clippy::cast_precision_loss, reason = "a handful of wrapped lines")]
    Some(crate::table::PADDING_Y + at.pitch * (target as f32 + 0.5))
}

/// One visual line's slice of a wrapped grid row and the extent of what is selected on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineBand {
    /// Where the tint starts along the row.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
    /// How far below the row's top the line's box starts.
    pub top: f32,
    /// How tall the box is.
    pub height: f32,
}

/// A selection's tint on a grid row whose cells wrapped, one band per visual line (MDEDIT-226).
///
/// `None` when no cell in the row wrapped, and the caller draws the row as it always did. A line's
/// box is one pitch tall below the row's top padding, the first one reaching up to the row's top and
/// the last down to its bottom, so the bands tile the row without overlapping. Cells are matched by
/// line number, so a selection across two cells shares a band where they share a line.
///
/// `whole_row` says the selection began before the row, which puts the first band's left edge at the
/// row's own, and `past_row` that it runs on past it, which gives the last band the little extra
/// width that reads as the line break.
#[must_use]
pub fn selection_bands(
    chunk: &Chunk<'_>,
    row: usize,
    selected: impl Fn(ByteOffset) -> bool,
    whole_row: bool,
    past_row: Option<f32>,
) -> Option<Vec<LineBand>> {
    let grid = chunk.grid?;
    let line = chunk.layout.lines.get(row)?;
    let cells = grid.cells.get(row)?;
    let pad = crate::table::PADDING_Y;

    let mut pitch = None;
    let mut lines = 0;
    let mut spans: Vec<Option<(f32, f32)>> = Vec::new();
    for cell in cells {
        let baselines = cell_baselines(line, *cell);
        if let Some(found) = baseline_pitch(&baselines) {
            pitch = Some(pitch.map_or(found, |had: f32| had.min(found)));
        }
        lines = lines.max(baselines.len());
        spans.resize(lines, None);
        for glyph in line
            .glyphs
            .iter()
            .filter(|glyph| in_cell(glyph, *cell) && selected(chunk.rebase(glyph.source.start())))
        {
            let Some(index) = baselines
                .iter()
                .position(|baseline| baseline.total_cmp(&glyph.pos.y).is_eq())
            else {
                continue;
            };
            let (from, to) = (glyph.pos.x, glyph.pos.x + glyph.advance);
            spans[index] = Some(spans[index].map_or((from, to), |(a, b)| (a.min(from), b.max(to))));
        }
    }
    let pitch = pitch?;

    // Only pipes or a line break selected: no line of text to tint, and a band the row's height would
    // be a highlight on text nobody selected.
    let Some(last_selected) = spans.iter().rposition(Option::is_some) else {
        return Some(Vec::new());
    };
    let mut bands = Vec::new();
    for (index, span) in spans.iter().enumerate() {
        let Some((mut from, mut to)) = *span else {
            continue;
        };
        if index == 0 && whole_row {
            from = 0.0;
        }
        if index == last_selected
            && let Some(extra) = past_row
        {
            to += extra;
        }
        #[allow(clippy::cast_precision_loss, reason = "a handful of wrapped lines")]
        let (top, bottom) = {
            let line_top = |index: usize| pad + pitch * index as f32;
            (
                if index == 0 { 0.0 } else { line_top(index) },
                if index + 1 == lines {
                    line_top(lines) + pad
                } else {
                    line_top(index + 1)
                },
            )
        };
        bands.push(LineBand {
            from,
            to,
            top,
            height: bottom - top,
        });
    }
    Some(bands)
}

/// Where the top of visual line `row` is, measured from the top of the chunk.
#[must_use]
pub fn row_top(chunk: &Chunk<'_>, row: usize) -> f32 {
    chunk
        .layout
        .lines
        .iter()
        .take(row)
        .map(|line| line.height)
        .sum()
}
