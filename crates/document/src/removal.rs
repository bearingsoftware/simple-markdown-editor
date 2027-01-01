//! Taking a table out without moving what is around it: from a quote or list item (MDEDIT-254),
//! or from between blocks that meet once it has gone (MDEDIT-262).
//!
//! What a list marker looks like and what an emptied one turns into are the parser's to say, so no
//! shape is recognised here: a few edits are tried, and the first whose reparse leaves everything
//! else where it was is the one made.

use std::ops::Range;

use mdedit_language::BlockKind;
use mdedit_offsets::{ByteOffset, ByteSpan};

use crate::Document;
use crate::ending::{line_body, lines_inclusive};
use crate::table::{Table, prefix_len};

/// `span` written over with `left`.
pub(crate) type Edit = (ByteSpan, String);

/// A quote, list item, footnote or definition, and where it starts in the text.
type Container = (BlockKind, usize);

/// Whether other blocks can be inside a block of this kind, so that it is something to stay in.
/// `Other` is a footnote or a definition.
const fn holds_blocks(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::BlockQuote | BlockKind::ListItem | BlockKind::Other
    )
}

/// A block's start, the byte after it, and its text.
type Extent<'a> = (usize, usize, &'a str);

/// How many of a line's markers are tried for removal, each at the cost of a parse.
const MARKERS_TRIED: usize = 4;

/// What a parse says is in a text, and where. Every list is in the order of its starts.
struct Shape<'a> {
    /// Each block that others can be inside, outermost first, with the byte after it.
    containers: Vec<(Container, usize)>,
    /// The index of the container each is directly inside, parallel to `containers`.
    parents: Vec<Option<usize>>,
    /// Every block but a paragraph, which a list loses on turning tight, a list, which its items
    /// stand for, and quotes and items, which are containers.
    leaves: Vec<(BlockKind, Extent<'a>)>,
}

impl<'a> Shape<'a> {
    fn of(doc: &Document, text: &'a str) -> Self {
        let mut shape = Self {
            containers: Vec::new(),
            parents: Vec::new(),
            leaves: Vec::new(),
        };
        for block in doc.blocks() {
            let (kind, end) = (block.kind(), block.span().end().get());
            let slice = block.span().slice(text);
            // The parser starts some blocks on the blanks, `>` or line break before them.
            let from = |rest: &str| block.span().start().get() + slice.len() - rest.len();
            let start = from(if kind == BlockKind::ListItem {
                slice.trim_start_matches(|c: char| c.is_whitespace() || c == '>')
            } else {
                slice.trim_start()
            });
            if holds_blocks(kind) {
                shape.containers.push(((kind, start), end));
            }
            match kind {
                BlockKind::ListItem
                | BlockKind::BlockQuote
                | BlockKind::Paragraph
                | BlockKind::List
                | BlockKind::TableRow
                | BlockKind::TableCell => {}
                // A footnote or a definition is a leaf too, for its own sake.
                _ => shape.leaves.push((kind, (start, end, slice.trim()))),
            }
        }
        let mut open: Vec<usize> = Vec::new();
        for (index, &((_, start), _)) in shape.containers.iter().enumerate() {
            shape.close(&mut open, start);
            shape.parents.push(open.last().copied());
            open.push(index);
        }
        shape
    }

    /// Takes off the end of `open` the containers that have ended by `at`. They nest, so one that
    /// has not ended has none behind it that has.
    fn close(&self, open: &mut Vec<usize>, at: usize) {
        while open
            .last()
            .and_then(|&index| self.containers.get(index))
            .is_some_and(|&(_, end)| end <= at)
        {
            open.pop();
        }
    }

    /// The innermost container around each of `points`, which are in order.
    fn innermost<'s>(&'s self, points: &'s [usize]) -> impl Iterator<Item = Option<usize>> + 's {
        let mut next = self.containers.iter().enumerate().peekable();
        let mut open: Vec<usize> = Vec::new();
        points.iter().map(move |&at| {
            while let Some((index, &((_, start), _))) =
                next.next_if(|&(_, &((_, start), _))| start <= at)
            {
                self.close(&mut open, start);
                open.push(index);
            }
            self.close(&mut open, at);
            open.last().copied()
        })
    }
}

/// Where the list markers of `prefix`, the start of one line, are.
fn markers(prefix: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rest) = prefix.get(at..).filter(|rest| !rest.is_empty()) {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let marker = match rest.as_bytes().get(digits) {
            Some(b'.' | b')') if digits > 0 => digits + 1,
            Some(b'-' | b'*' | b'+') if digits == 0 => 1,
            _ => 0,
        };
        if marker > 0 {
            found.push(at);
        }
        // Anything else, a quote's marker, a blank or a task's box, is a byte to pass over.
        at += marker
            .max(digits)
            .max(rest.chars().next().map_or(1, char::len_utf8));
    }
    found
}

/// The text before the edit, as far as an edit is held to it.
struct Original<'a> {
    shape: Shape<'a>,
    /// From the start of the table's first line to the byte after its last.
    lines: Range<usize>,
    /// Where the table itself starts.
    start: usize,
    /// Where the list markers before the table on its first line are.
    markers: Vec<usize>,
    /// The first content of each line outside the table, and the innermost container around it.
    points: Vec<usize>,
    around: Vec<Option<usize>>,
    /// Which containers have text of their own outside the table, parallel to the shape's.
    held: Vec<bool>,
    /// Whether indented code on each side of the table may become one block, as two lists may.
    code_may_merge: bool,
}

impl<'a> Original<'a> {
    fn of(
        shape: Shape<'a>,
        text: &str,
        table: Range<usize>,
        start: usize,
        found: Vec<usize>,
    ) -> Self {
        // The first content of each line outside the table.
        let mut points = Vec::new();
        let mut at = 0;
        for row in lines_inclusive(text) {
            let body = line_body(row);
            let content = body.trim_start_matches(|c: char| c.is_whitespace() || c == '>');
            if !content.is_empty() && (at + row.len() <= table.start || at >= table.end) {
                points.push(at + body.len() - content.len());
            }
            at += row.len();
        }
        let around: Vec<Option<usize>> = shape.innermost(&points).collect();
        // Which containers have text of their own outside the table. A parent comes before what is
        // inside it, so one pass from the end reaches every ancestor.
        let mut held = vec![false; shape.containers.len()];
        for &index in around.iter().flatten() {
            if let Some(held) = held.get_mut(index) {
                *held = true;
            }
        }
        for index in (0..held.len()).rev() {
            if let (Some(true), Some(&Some(parent))) = (held.get(index), shape.parents.get(index))
                && let Some(held) = held.get_mut(parent)
            {
                *held = true;
            }
        }
        let markers = found
            .into_iter()
            .map(|marker| table.start + marker)
            .collect();
        Self {
            shape,
            lines: table,
            start,
            markers,
            points,
            around,
            held,
            code_may_merge: false,
        }
    }

    /// Whether `after`, with `removed` written over by `written` bytes, has everything outside the
    /// table where it was. The cheapest checks come first.
    fn survives(&self, removed: ByteSpan, written: usize, after: &Shape<'_>) -> bool {
        let start = self.start;
        let (from, to) = (removed.start().get(), removed.end().get());
        let moved = |at: usize| {
            if at < from {
                Some(at)
            } else {
                (at >= to).then(|| at - to + from + written)
            }
        };
        let carried = |&(kind, at): &Container| moved(at).map(|at| (kind, at));

        // A marker left behind that makes no item is read as text, or part of a rule.
        let markers_left = self
            .markers
            .iter()
            .copied()
            .filter(|&marker| marker < from)
            .all(|marker| {
                let first = after
                    .containers
                    .partition_point(|&((_, at), _)| at < marker);
                after
                    .containers
                    .iter()
                    .skip(first)
                    .take_while(|&&((_, at), _)| at == marker)
                    .any(|&((kind, _), _)| kind == BlockKind::ListItem)
            });
        if !markers_left {
            return false;
        }

        // The table's own blocks are not among those that have to survive. A block around the
        // table loses it, so its text is not the same.
        let mut leaves = self
            .shape
            .leaves
            .iter()
            .filter(|(_, (at, ..))| !(start..self.lines.end).contains(at))
            .peekable();
        let mut now = after.leaves.iter();
        while let Some(&(kind, (at, until, text))) = leaves.next() {
            let Some(&(now_kind, (now_at, now_until, now_text))) = now.next() else {
                return false;
            };
            // Two runs of indented code with only the table between them are one without it, which
            // shows as the first now reaching over the second.
            let joined = leaves.next_if(|&&(next_kind, (_, next_until, _))| {
                self.code_may_merge
                    && [kind, next_kind] == [BlockKind::CodeBlock; 2]
                    && moved(next_until).is_some_and(|end| end <= now_until)
            });
            let holds_table = at <= start && start < until;
            let same_text = holds_table || joined.is_some() || text == now_text;
            if kind != now_kind || moved(at) != Some(now_at) || !same_text {
                return false;
            }
        }
        if now.next().is_some() {
            return false;
        }

        // Both lists are in source order, so they are walked together. `now` is what each of
        // the containers has become.
        let mut kept = after.containers.iter().enumerate().peekable();
        let mut now: Vec<Option<usize>> = Vec::with_capacity(self.shape.containers.len());
        for (&(container, until), &held) in self.shape.containers.iter().zip(&self.held) {
            let became = carried(&container)
                .and_then(|container| kept.next_if(|&(_, &(kept, _))| kept == container));
            // One that held only the table may go.
            if became.is_none() && !(container.1 <= start && start < until && !held) {
                return false;
            }
            now.push(became.map(|(index, _)| index));
        }
        // Nothing new, and what is left is inside what it was inside, an empty quote included.
        let now_of = |index: Option<usize>| index.and_then(|at| now.get(at).copied().flatten());
        let nested = kept.next().is_none()
            && self
                .shape
                .parents
                .iter()
                .zip(&now)
                .filter_map(|(&parent, &now)| now.map(|now| (parent, now)))
                .all(|(parent, now)| after.parents.get(now).copied() == Some(now_of(parent)));

        let moved_points: Option<Vec<usize>> = self.points.iter().map(|&at| moved(at)).collect();
        nested
            && moved_points.is_some_and(|points| {
                after
                    .innermost(&points)
                    .eq(self.around.iter().map(|&index| now_of(index)))
            })
    }
}

impl Document {
    /// The edit that deletes `table` from its quote or list item and changes nothing else, if one
    /// of those tried does.
    pub(crate) fn contained_removal(&self, table: &Table) -> Option<Edit> {
        let text = self.to_string();
        let start = table.span.start().get();
        let line = self.source_line(table.span.start()).start().get();
        let ending = self.ending_after(table.span.end());
        let end = table.span.end().get() + ending.len();
        let next = self.past_blank_lines(ByteOffset::new(end), table).get();
        let found = markers(text.get(line..start)?);
        let span =
            |from: usize, to: usize| ByteSpan::new(ByteOffset::new(from), ByteOffset::new(to));

        // The table alone, leaving an empty line of its container. Then the blank lines after it
        // too, as an item may open with only one. Then its line's markers, innermost first.
        let mut tried = vec![self.line_removal(table.span)];
        if next > end {
            tried.push((span(start, next), ending.to_owned()));
        }
        if found.is_empty() {
            tried.push(self.line_removal(span(line, next)));
        }
        tried.extend(
            found
                .iter()
                .rev()
                .take(MARKERS_TRIED)
                .map(|&marker| self.line_removal(span(line + marker, table.span.end().get()))),
        );

        let original = Original::of(Shape::of(self, &text), &text, line..end, start, found);
        tried.into_iter().find(|(removed, left)| {
            let mut edited = text.clone();
            edited.replace_range(removed.range(), left);
            let doc = Self::from(edited.as_str());
            original.survives(*removed, left.len(), &Shape::of(&doc, &edited))
        })
    }

    /// The edit that deletes `table`, which is in no container, and changes nothing else: `lines`
    /// going whole, else the table alone, leaving an empty line. `None` if neither does.
    ///
    /// Only where [`removal_may_harm`](Self::removal_may_harm) is it checked, so that an ordinary
    /// delete costs no parse.
    pub(crate) fn top_level_removal(&self, table: &Table, lines: ByteSpan) -> Option<Edit> {
        let plain = self.line_removal(lines);
        if !self.removal_may_harm(lines) {
            return Some(plain);
        }
        let text = self.to_string();
        let mut original = Original::of(
            Shape::of(self, &text),
            &text,
            lines.range(),
            table.span.start().get(),
            Vec::new(),
        );
        original.code_may_merge = true;
        [plain, self.line_removal(table.span)]
            .into_iter()
            .find(|(removed, left)| {
                let mut edited = text.clone();
                edited.replace_range(removed.range(), left);
                let doc = Self::from(edited.as_str());
                original.survives(*removed, left.len(), &Shape::of(&doc, &edited))
            })
    }

    /// Whether anything could move into a container or change kind when `lines`, a table's, go.
    ///
    /// Text that is indented can join the list, footnote or definition above, and `:` can make a
    /// term of the paragraph above, however many blank lines are between. A reference definition
    /// is no block, so a `:` after it does the same. One is a `[` line holding `]:`; a label split
    /// over two lines goes unnoticed. With no blank line on either side, the next line meets a
    /// paragraph it may not be able to interrupt.
    fn removal_may_harm(&self, lines: ByteSpan) -> bool {
        let blank = |at: ByteOffset| {
            let line = self.rope().byte_slice(self.source_line(at).range());
            // As the parser has it: a line with a no-break space on it is not blank.
            line.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
        };
        let above = lines.start().get().checked_sub(1);
        if above.is_some_and(|at| !blank(ByteOffset::new(at))) && !blank(lines.end()) {
            return true;
        }
        // How the first line with content after the table starts.
        let mut first = None;
        let from = lines.end().get();
        for (at, byte) in (from..).zip(self.rope().bytes_at(from)) {
            match byte {
                b'\r' | b'\n' => first = None,
                b' ' | b'\t' => {
                    first.get_or_insert(byte);
                }
                b'[' if first.is_none() => {
                    let line = self.source_line(ByteOffset::new(at));
                    return self
                        .rope()
                        .byte_slice(line.range())
                        .to_string()
                        .contains("]:");
                }
                _ => return matches!(first.unwrap_or(byte), b' ' | b'\t' | b':'),
            }
        }
        false
    }

    /// The start of the first line at or after `at` that is more than `table`'s container prefix.
    fn past_blank_lines(&self, mut at: ByteOffset, table: &Table) -> ByteOffset {
        let depth = table.depth();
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

    /// Whether the byte at `at` is inside a block that others can be inside.
    pub(crate) fn in_container(&self, at: ByteOffset) -> bool {
        self.blocks().iter().any(|block| {
            holds_blocks(block.kind()) && block.span().start() <= at && at < block.span().end()
        })
    }
}
