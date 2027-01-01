//! A table as rows and cells, editable as a grid and written back aligned (MDEDIT-128).
//!
//! # Why this re-serializes, when nothing else may
//!
//! `AGENTS.md`'s first rule is that the buffer is the source of truth and the document is never
//! re-serialized. This module rewrites a whole table block, and it is inside that rule rather than a
//! fourth exception to it: the rule permits re-serializing **the block under the cursor**, spliced
//! back at its span. Two things make it safe, and both are load-bearing:
//!
//! - **Every rewrite is inside one [`Document::transact`]**, so one Ctrl+Z restores every byte.
//! - **Nothing here is reachable from a save or a timer.** Only a user asking for a row or a column
//!   gets here. That is the whole difference between "the editor reformatted my file" and "I asked
//!   it to".
//!
//! The stated cost, accepted on the ticket: an edit touches rows the user did not edit, so the diff
//! of a one-cell change can show the whole table. A table whose source is ragged is unreadable in
//! every tool that is not this editor, which is the trade.
//!
//! # What is *not* rewritten
//!
//! **A line's container prefix is kept as written** (MDEDIT-254): the `>` markers and indent that
//! put a row inside a quote or a list item.
//!
//! **A cell's text is moved, never re-rendered.** It is taken as bytes and put back as bytes, so
//! inline emphasis keeps its own token, an escaped `\|` stays escaped, and a link keeps whatever
//! form it was written in. Only the padding around a cell and the dashes under it are this module's
//! to write.
//!
//! **Column alignment survives.** Changing `:---` is out of scope for the editing controls, which
//! makes preserving it a requirement rather than a nicety: a re-pad that quietly dropped a colon
//! would change how the table renders everywhere else without anyone asking it to.

use mdedit_language::{Block, BlockKind};
use mdedit_offsets::{ByteOffset, ByteSpan};

use crate::Document;
use crate::ending::{line_body, lines_inclusive};

/// The narrowest a column may be written, because `---` is the shortest delimiter GFM accepts.
const MIN_WIDTH: usize = 3;

/// Whether `at` is inside `span`, counting the end.
///
/// A caret at the end of a cell is in that cell — it is where typing appends to it — so this is
/// inclusive at both ends rather than a half-open range.
fn holds(span: ByteSpan, at: ByteOffset) -> bool {
    span.start().get() <= at.get() && at.get() <= span.end().get()
}

/// What a column's delimiter says about its alignment.
///
/// Read and written back, never changed here — see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    /// `---`, the default.
    None,
    /// `:---`
    Left,
    /// `:---:`
    Centre,
    /// `---:`
    Right,
}

impl Alignment {
    /// Reads one cell of a delimiter row.
    fn of(cell: &str) -> Self {
        let cell = cell.trim();
        match (cell.starts_with(':'), cell.ends_with(':')) {
            (true, true) => Self::Centre,
            (true, false) => Self::Left,
            (false, true) => Self::Right,
            (false, false) => Self::None,
        }
    }

    /// Writes one, `width` characters wide.
    fn write(self, width: usize) -> String {
        let dashes = |count: usize| "-".repeat(count.max(1));
        match self {
            Self::None => dashes(width),
            Self::Left => format!(":{}", dashes(width - 1)),
            Self::Right => format!("{}:", dashes(width - 1)),
            Self::Centre => format!(":{}:", dashes(width - 2)),
        }
    }
}

/// A table, taken apart into the pieces an edit acts on.
///
/// The cells are owned text rather than spans because every operation moves them: inserting a column
/// shifts every cell after it, and a span would be stale the moment the first byte changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The whole table in the buffer, its trailing newline excluded.
    pub span: ByteSpan,
    /// Every row, header first. The delimiter row is not one of them: it is syntax describing the
    /// columns, and carrying it as a row would put an empty row under every header.
    pub rows: Vec<Vec<String>>,
    /// One per column, from the delimiter row.
    pub alignments: Vec<Alignment>,
    /// Each row's span in the source as read, parallel to `rows`. Not updated by edits to `rows`.
    row_spans: Vec<ByteSpan>,
    /// What each source line ends with: the header, the delimiter, then each body row. The last is
    /// whatever follows `span` in the buffer, which may be nothing.
    endings: Vec<&'static str>,
    /// What precedes each source line, as written, parallel to `endings`. The header's is empty:
    /// its own is outside `span`, and may hold a list marker.
    prefixes: Vec<String>,
}

/// Which source line row `row` is on. The delimiter is line one.
const fn line_of(row: usize) -> usize {
    if row == 0 { 0 } else { row + 1 }
}

impl Table {
    /// How many columns the widest row has.
    ///
    /// Ragged tables are legal — GFM pads a short row and drops a long one's extra cells — so this
    /// is the count everything is written to.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// Which bytes row `row` covers in the source, between its outer pipes.
    ///
    /// Interior pipes are included and the leading and trailing pipe are not, so a selection does not
    /// take the table's scaffolding onto the clipboard. A row written without an outer pipe starts or
    /// ends at its first or last non-blank byte instead. `row` counts as [`Table::rows`] does, so the
    /// delimiter row is skipped.
    ///
    /// Taken from the source lines when the table was read, never from [`render`](Self::render): the
    /// two are the same length only for a table that is already aligned.
    #[must_use]
    pub fn row_span(&self, row: usize) -> Option<ByteSpan> {
        self.row_spans.get(row).copied()
    }

    /// Keeps the line endings in step with a row inserted at `at`. `ending` is that of the row it
    /// was added beside, which is the caret's.
    fn add_ending(&mut self, at: usize, ending: &'static str) {
        let line = line_of(at);
        let length = self.endings.len();
        match self.endings.last_mut() {
            // Added after a last line with no ending: that one now needs one, and the new one has
            // none.
            Some(last) if last.is_empty() && line >= length => {
                *last = ending;
                self.endings.push("");
            }
            _ => self.endings.insert(line.min(length), ending),
        }
    }

    /// Drops the ending of the deleted row `row`. A table that ended without one still does.
    fn remove_ending(&mut self, row: usize) {
        let line = line_of(row);
        if line >= self.endings.len() {
            return;
        }
        let removed = self.endings.remove(line);
        if removed.is_empty()
            && line == self.endings.len()
            && let Some(last) = self.endings.last_mut()
        {
            *last = "";
        }
    }

    /// Gives a row inserted at `at` the prefix of the line above it, which below the header is the
    /// delimiter's.
    fn add_prefix(&mut self, at: usize) {
        let line = line_of(at).min(self.prefixes.len());
        let above = self.prefixes.get(line.saturating_sub(1)).cloned();
        self.prefixes.insert(line, above.unwrap_or_default());
    }

    /// Writes the table back out with its pipes aligned, each line prefixed and ending as it did.
    ///
    /// Widths are counted in **characters, not bytes or display columns**. Bytes would misalign
    /// every non-ASCII table; true display width needs the font, which this crate deliberately
    /// cannot see. A CJK table is therefore aligned by count and will still look ragged in a
    /// proportional editor — the same compromise every Markdown formatter makes.
    #[must_use]
    pub fn render(&self) -> String {
        let widths = self.widths();
        let mut out = String::new();
        for (index, row) in self.rows.iter().enumerate() {
            out.push_str(self.prefix(line_of(index)));
            out.push_str(&Self::write_row(row, &widths));
            out.push_str(self.ending(line_of(index)));
            if index == 0 {
                out.push_str(self.prefix(1));
                out.push_str(&self.write_delimiter(&widths));
                out.push_str(self.ending(1));
            }
        }
        out
    }

    fn ending(&self, line: usize) -> &'static str {
        self.endings.get(line).copied().unwrap_or("\n")
    }

    fn prefix(&self, line: usize) -> &str {
        self.prefixes.get(line).map_or("", String::as_str)
    }

    /// The width each column is written to: its widest cell, and never under [`MIN_WIDTH`].
    fn widths(&self) -> Vec<usize> {
        (0..self.columns())
            .map(|column| {
                self.rows
                    .iter()
                    .filter_map(|row| row.get(column))
                    .map(|cell| cell.chars().count())
                    .max()
                    .unwrap_or(0)
                    .max(MIN_WIDTH)
            })
            .collect()
    }

    fn write_row(row: &[String], widths: &[usize]) -> String {
        let mut out = String::from("|");
        for (column, width) in widths.iter().enumerate() {
            let cell = row.get(column).map_or("", String::as_str);
            let pad = width.saturating_sub(cell.chars().count());
            out.push(' ');
            out.push_str(cell);
            out.push_str(&" ".repeat(pad));
            out.push_str(" |");
        }
        out
    }

    fn write_delimiter(&self, widths: &[usize]) -> String {
        let mut out = String::from("|");
        for (column, width) in widths.iter().enumerate() {
            let alignment = self
                .alignments
                .get(column)
                .copied()
                .unwrap_or(Alignment::None);
            out.push(' ');
            out.push_str(&alignment.write(*width));
            out.push_str(" |");
        }
        out
    }
}

impl Document {
    /// The table the caret is in, taken apart (MDEDIT-128).
    ///
    /// `None` when the caret is not in one, which is what every operation below checks first and
    /// what the toolbar's contextual group asks.
    #[must_use]
    pub fn table_at(&self, at: ByteOffset) -> Option<Table> {
        let table = self
            .blocks()
            .iter()
            .find(|block| block.kind() == BlockKind::Table && holds(block.span(), at))?
            .span();

        let text = self.rope().byte_slice(table.range()).to_string();
        // The span may take in the newline that ends the last row; the model is the rows themselves.
        let body = text.trim_end_matches(['\r', '\n']);
        let span = ByteSpan::new(
            table.start(),
            ByteOffset::new(table.start().get() + body.len()),
        );
        let mut endings: Vec<&'static str> = lines_inclusive(body)
            .map(|line| match &line[line_body(line).len()..] {
                "\r\n" => "\r\n",
                "\r" => "\r",
                _ => "\n",
            })
            .collect();
        if let Some(last) = endings.last_mut() {
            *last = self.ending_after(span.end());
        }

        let depth = quote_depth(body);
        let (prefixes, sources): (Vec<String>, Vec<&str>) = lines_inclusive(body)
            .map(line_body)
            .enumerate()
            .map(|(index, line)| {
                let from = if index == 0 {
                    0
                } else {
                    prefix_len(line, depth)
                };
                let (prefix, rest) = line.split_at(from);
                (prefix.to_owned(), rest)
            })
            .unzip();

        let mut lines = sources.into_iter();
        let header = split_row(lines.next()?);
        let alignments: Vec<Alignment> = split_row(lines.next()?)
            .iter()
            .map(|cell| Alignment::of(cell))
            .collect();

        let mut rows = vec![header];
        rows.extend(lines.map(split_row));

        let row_spans = source_row_spans(table.start().get(), &text);

        Some(Table {
            span,
            rows,
            alignments,
            row_spans,
            endings,
            prefixes,
        })
    }

    /// [`table_at`](Self::table_at), or `None` where the parser reads the cells differently from
    /// [`split_row`], as it does `\\|`: writing those back would move text between cells.
    fn editable_table(&self, at: ByteOffset) -> Option<Table> {
        let table = self.table_at(at)?;
        let mut blocks = self.blocks().iter().skip_while(|block| {
            block.kind() != BlockKind::Table || block.span().start() != table.span.start()
        });
        blocks.next()?;

        let (mut rows, mut column) = (0, 0);
        for block in blocks {
            match block.kind() {
                BlockKind::TableRow => {
                    rows += 1;
                    column = 0;
                }
                BlockKind::TableCell => {
                    let read = self.rope().byte_slice(block.span().range()).to_string();
                    // A row the parser padded has empty cells the split does not.
                    let split = table.rows.get(rows - 1)?.get(column);
                    if read.trim() != split.map_or("", String::as_str) {
                        return None;
                    }
                    column += 1;
                }
                _ => break,
            }
        }
        // No source is known to differ here. The check stays because the operations index `rows` by
        // the parser's row, and would panic past its end.
        (rows == table.rows.len()).then_some(table)
    }

    /// Which row and column of its table the caret is in, header row included as row zero.
    #[must_use]
    pub fn caret_cell(&self) -> Option<(usize, usize)> {
        let at = self.selection().head();
        let table = self
            .blocks()
            .iter()
            .find(|block| block.kind() == BlockKind::Table && holds(block.span(), at))?
            .span();

        let mut row = 0;
        let mut column = 0;
        let mut seen_row = false;
        for block in self.blocks() {
            if block.span().start() < table.start() || block.span().end() > table.end() {
                continue;
            }
            match block.kind() {
                BlockKind::TableRow => {
                    if seen_row {
                        row += 1;
                    }
                    seen_row = true;
                    column = 0;
                }
                BlockKind::TableCell => {
                    if holds(block.span(), at) {
                        return Some((row, column));
                    }
                    column += 1;
                }
                _ => {}
            }
        }
        None
    }
}

/// The operations the toolbar's table group performs.
///
/// Each is one [`Document::transact`], so the edit and the re-pad it forces are one undo step. Each
/// returns whether it did anything: `false` means the caret was not in a table, which is what the
/// caller shows a disabled button for.
impl Document {
    /// Inserts an empty row above or below the one the caret is in.
    ///
    /// **Above the header row inserts below it instead.** A row above the header would become the
    /// header, silently demoting the one the user wrote — GFM has no table without a header, so
    /// there is no honest way to put a body row first.
    pub fn insert_table_row(&mut self, below: bool) -> bool {
        let Some((row, _)) = self.caret_cell() else {
            return false;
        };
        let Some(mut table) = self.editable_table(self.selection().head()) else {
            return false;
        };

        let at = if below || row == 0 { row + 1 } else { row };
        table.rows.insert(at, vec![String::new(); table.columns()]);
        table.add_ending(at, self.ending_at(self.selection().head()));
        table.add_prefix(at);
        self.rewrite(&table)
    }

    /// Inserts an empty column left or right of the one the caret is in.
    pub fn insert_table_column(&mut self, right: bool) -> bool {
        let Some((_, column)) = self.caret_cell() else {
            return false;
        };
        let Some(mut table) = self.editable_table(self.selection().head()) else {
            return false;
        };

        let at = if right { column + 1 } else { column };
        for row in &mut table.rows {
            row.insert(at.min(row.len()), String::new());
        }
        table
            .alignments
            .insert(at.min(table.alignments.len()), Alignment::None);
        self.rewrite(&table)
    }

    /// Deletes the row the caret is in.
    ///
    /// **The header row cannot be deleted on its own.** Without it what is left is not a table, so
    /// the honest answers were to delete the whole table or to refuse; it refuses, because a control
    /// labelled "delete row" removing five is not what anybody pressed it for. Delete Table is
    /// beside it for that.
    pub fn delete_table_row(&mut self) -> bool {
        let Some((row, _)) = self.caret_cell() else {
            return false;
        };
        if row == 0 {
            return false;
        }
        let Some(mut table) = self.editable_table(self.selection().head()) else {
            return false;
        };
        table.rows.remove(row);
        table.remove_ending(row);
        table.prefixes.remove(line_of(row));
        self.rewrite(&table)
    }

    /// Deletes the column the caret is in.
    ///
    /// Refuses on the last column, for the reason [`delete_table_row`](Self::delete_table_row)
    /// refuses on the header: a table with no columns is not a table.
    pub fn delete_table_column(&mut self) -> bool {
        let Some((_, column)) = self.caret_cell() else {
            return false;
        };
        let Some(mut table) = self.editable_table(self.selection().head()) else {
            return false;
        };
        if table.columns() <= 1 {
            return false;
        }

        for row in &mut table.rows {
            if column < row.len() {
                row.remove(column);
            }
        }
        if column < table.alignments.len() {
            table.alignments.remove(column);
        }
        self.rewrite(&table)
    }

    /// Deletes the whole table.
    ///
    /// Outside any container its lines go whole. Inside one, the first line's prefix and the last
    /// line's ending stay, as an empty line of that container: nothing after can join the prefix or
    /// leave the container (MDEDIT-254).
    pub fn delete_table(&mut self) -> bool {
        let Some(table) = self.table_at(self.selection().head()) else {
            return false;
        };
        let start = table.span.start();
        let line = self.source_line(start).start();
        let prefix = self.rope().byte_slice(line.get()..start.get()).to_string();
        let ending = self.ending_after(table.span.end());
        let end = ByteOffset::new(table.span.end().get() + ending.len());
        let item = self
            .blocks()
            .iter()
            .filter(|block| {
                block.kind() == BlockKind::ListItem
                    && holds(block.span(), start)
                    && start < block.span().end()
            })
            .max_by_key(|block| block.span().start())
            .map(Block::span);

        let (span, left) = match item {
            Some(item) if self.is_bare_marker(item.start(), start) => {
                // A list item may open with only one blank line, so where the item goes on after
                // the table, the blank lines go too.
                let next = self.past_blank_lines(end, &table);
                let goes_on = next < item.end();
                let emptied = match (goes_on, item.start() < line) {
                    (false, _) => (table.span, ""),
                    (true, true) => (ByteSpan::new(line, next), ""),
                    (true, false) => (ByteSpan::new(start, next), ending),
                };
                if self.keeps_item(emptied, item.start()) {
                    emptied
                } else if goes_on {
                    return false;
                } else {
                    // An empty item cannot interrupt a paragraph, so the marker goes too.
                    (ByteSpan::new(item.start(), table.span.end()), "")
                }
            }
            None if prefix.trim().is_empty() => (ByteSpan::new(line, end), ""),
            _ => (table.span, ""),
        };

        self.transact(|doc| {
            let ok = if left.is_empty() {
                doc.remove_lines(span)
            } else {
                doc.replace(span, left).is_ok()
            };
            if ok {
                doc.set_selection(crate::Selection::caret(span.start()));
            }
            ok
        })
    }

    /// Whether there is still a list item at `item` once `span` is written over with `left`.
    fn keeps_item(&self, (span, left): (ByteSpan, &str), item: ByteOffset) -> bool {
        let mut text = self.to_string();
        text.replace_range(span.range(), left);
        Self::from(text.as_str())
            .blocks()
            .iter()
            .any(|block| block.kind() == BlockKind::ListItem && block.span().start() == item)
    }

    /// Whether only a list marker, with or without a task's box, stands between the item starting
    /// at `item` and `table`. A quote opening between them is content of the item.
    fn is_bare_marker(&self, item: ByteOffset, table: ByteOffset) -> bool {
        let quoted = self.blocks().iter().any(|block| {
            block.kind() == BlockKind::BlockQuote
                && block.span().start() > item
                && block.span().start() <= table
        });
        if quoted {
            return false;
        }
        // Any `>` left is the prefix of the table's own line, below the marker's.
        let text = self.rope().byte_slice(item.get()..table.get()).to_string();
        // A top-level item's span takes in its indent.
        let text = text
            .trim_start()
            .trim_end_matches(|c: char| c.is_whitespace() || c == '>');
        let text = ["[ ]", "[x]", "[X]"]
            .iter()
            .find_map(|task| text.strip_suffix(task))
            .map_or(text, str::trim_end);
        matches!(text, "-" | "*" | "+")
            || text
                .strip_suffix(['.', ')'])
                .is_some_and(|number| number.bytes().all(|b| b.is_ascii_digit()))
    }

    /// The start of the first line at or after `at` that is more than `table`'s container prefix.
    fn past_blank_lines(&self, mut at: ByteOffset, table: &Table) -> ByteOffset {
        let depth = table.prefix(1).matches('>').count();
        while at.get() < self.rope().len_bytes() {
            let line = self.source_line(at);
            let text = self.rope().byte_slice(line.range()).to_string();
            if prefix_len(line_body(&text), depth) < line_body(&text).len() {
                break;
            }
            at = line.end();
        }
        at
    }

    /// Writes a changed table back over its own span, aligned.
    ///
    /// One transaction, so the caller's edit and this are one undo step — which is the whole reason
    /// re-padding on every edit is inside the byte-preservation rule rather than an exception to it.
    fn rewrite(&mut self, table: &Table) -> bool {
        let rendered = table.render();
        // `render` ends with the last line's ending, which `span` leaves out.
        let following = self.ending_after(table.span.end()).len();
        let span = ByteSpan::new(
            table.span.start(),
            ByteOffset::new(table.span.end().get() + following),
        );
        let rendered = self.fit_endings(span, &rendered);
        let last = table.endings.last().map_or(0, |ending| ending.len());

        self.transact(|doc| {
            let at = doc.selection().head();
            let ok = doc.replace(span, &rendered).is_ok();
            if ok {
                // The caret's byte moved with the padding around it. Clamping to the table keeps it
                // in the table rather than wherever the old offset now points.
                let end = ByteOffset::new(span.start().get() + rendered.len() - last);
                let at = out_of_prefix(table, span.start(), &rendered, at.min(end));
                doc.set_selection(crate::Selection::caret(at));
            }
            ok
        })
    }
}

/// `at`, or the start of its row's text where `at` is in the prefix of a line of `rendered`, which
/// is `table` as written at byte `base`.
fn out_of_prefix(table: &Table, base: ByteOffset, rendered: &str, at: ByteOffset) -> ByteOffset {
    let mut line_at = base.get();
    for (line, text) in lines_inclusive(rendered).enumerate() {
        let after = line_at + table.prefix(line).len();
        if (line_at..after).contains(&at.get()) {
            return ByteOffset::new(after);
        }
        line_at += text.len();
    }
    at
}

/// How many quotes the table `text` is in.
///
/// The delimiter row cannot begin with `>` any other way, so its markers give the depth.
fn quote_depth(text: &str) -> usize {
    lines_inclusive(text).nth(1).map_or(0, |line| {
        line.bytes()
            .take_while(|b| b.is_ascii_whitespace() || *b == b'>')
            .filter(|b| *b == b'>')
            .count()
    })
}

/// How many bytes of `line` come before its row: blanks, and no more than `depth` `>` markers, as
/// a cell may begin with one.
fn prefix_len(line: &str, depth: usize) -> usize {
    let bytes = line.as_bytes();
    let blanks = |from: usize| {
        bytes
            .iter()
            .skip(from)
            .take_while(|b| b.is_ascii_whitespace())
            .count()
    };
    let mut from = 0;
    for _ in 0..depth {
        let marker = from + blanks(from);
        if bytes.get(marker) != Some(&b'>') {
            break;
        }
        from = marker + 1;
    }
    from + blanks(from)
}

/// The span of each row's cells in `text`, which starts at byte `base` of the buffer.
///
/// One source line per row, header first, the delimiter line skipped. Pipes are found by scanning
/// the bytes, so `\|` is not taken for an outer pipe; a blank line yields an empty span at its start.
fn source_row_spans(base: usize, text: &str) -> Vec<ByteSpan> {
    let mut spans = Vec::new();
    let mut at = 0;
    let depth = quote_depth(text);
    for (index, raw) in lines_inclusive(text).enumerate() {
        let line_at = at;
        at += raw.len();
        if index == 1 {
            continue;
        }
        let line = line_body(raw);
        let bytes = line.as_bytes();
        // The first line's prefix is before the table's own span.
        let from = if index == 0 {
            0
        } else {
            prefix_len(line, depth)
        };
        let first = bytes
            .iter()
            .skip(from)
            .position(|b| !b.is_ascii_whitespace())
            .map(|at| at + from);
        let last = bytes.iter().rposition(|b| !b.is_ascii_whitespace());
        let (start, end) = match (first, last) {
            (Some(first), Some(last)) => {
                let leading = bytes.get(first) == Some(&b'|');
                let backslashes = bytes
                    .get(..last)
                    .unwrap_or_default()
                    .iter()
                    .rev()
                    .take_while(|&&b| b == b'\\')
                    .count();
                let trailing = bytes.get(last) == Some(&b'|') && backslashes % 2 == 0;
                (
                    if leading { first + 1 } else { first },
                    if trailing { last } else { last + 1 },
                )
            }
            _ => (0, 0),
        };
        spans.push(ByteSpan::new(
            ByteOffset::new(base + line_at + start),
            ByteOffset::new(base + line_at + end.max(start)),
        ));
    }
    spans
}

/// Splits one source row into its cells, without the pipes.
///
/// The leading and trailing pipes are optional in GFM, so an empty first or last piece from the
/// split is the pipe's own side rather than a cell. **A `\|` is not a cell boundary** — it is an
/// escaped pipe inside one, and splitting on it would cut a cell in half and lose the table.
fn split_row(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut escaped = false;
    for character in line.trim().chars() {
        match character {
            '\\' if !escaped => {
                escaped = true;
                cell.push(character);
            }
            '|' if !escaped => {
                cells.push(cell.trim().to_owned());
                cell = String::new();
            }
            _ => {
                escaped = false;
                cell.push(character);
            }
        }
    }
    cells.push(cell.trim().to_owned());

    // The pieces either side of the outer pipes, which are not cells.
    if cells.first().is_some_and(String::is_empty) {
        cells.remove(0);
    }
    if cells.last().is_some_and(String::is_empty) {
        cells.pop();
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::source_row_spans;

    /// A markdown parser would end the table at a row such as `> > x | y`, so this is asked of the
    /// scanner directly: only as many markers as the delimiter row has are prefix.
    #[test]
    fn only_the_delimiter_rows_depth_of_markers_is_stripped() {
        let text = "a | b\n> - | -\n> > x | y\n";
        let slices: Vec<&str> = source_row_spans(0, text)
            .iter()
            .map(|span| span.slice(text))
            .collect();
        assert_eq!(slices, ["a | b", "> x | y"]);
    }
}
