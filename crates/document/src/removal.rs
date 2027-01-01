//! Taking a table out of a quote or list item without moving what is around it (MDEDIT-254).
//!
//! What a list marker looks like and what an emptied one turns into are the parser's to say, so no
//! shape is recognised here: a few edits are tried, and the first whose reparse leaves everything
//! else where it was is the one made.

use std::collections::HashSet;

use mdedit_language::BlockKind;
use mdedit_offsets::{ByteOffset, ByteSpan};

use crate::Document;
use crate::ending::{line_body, lines_inclusive};
use crate::table::{Table, prefix_len};

/// `span` written over with `left`.
pub(crate) type Edit = (ByteSpan, String);

/// A quote, list item, footnote or definition, and where it starts in the text.
type Container = (BlockKind, usize);

/// A block's start, the byte after it, and its text.
type Extent<'a> = (usize, usize, &'a str);

/// How many of a line's markers are tried for removal, each at the cost of a parse.
const MARKERS_TRIED: usize = 4;

/// What a parse says is in a text, and where. Every list is in the order of its starts.
struct Shape<'a> {
    /// Each block that others can be inside, outermost first, with the byte after it.
    containers: Vec<(Container, usize)>,
    /// Every block but a paragraph, which a list loses on turning tight, a list, which its items
    /// stand for, and quotes and items, which are containers.
    leaves: Vec<(BlockKind, Extent<'a>)>,
    paragraphs: Vec<Extent<'a>>,
}

impl<'a> Shape<'a> {
    fn of(doc: &Document, text: &'a str) -> Self {
        let mut shape = Self {
            containers: Vec::new(),
            leaves: Vec::new(),
            paragraphs: Vec::new(),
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
            match kind {
                BlockKind::ListItem | BlockKind::BlockQuote => {
                    shape.containers.push(((kind, start), end));
                }
                BlockKind::Paragraph => shape.paragraphs.push((start, end, slice.trim())),
                BlockKind::List | BlockKind::TableRow | BlockKind::TableCell => {}
                _ => {
                    // A footnote or a definition: a leaf for its own sake, and around others.
                    if kind == BlockKind::Other {
                        shape.containers.push(((kind, start), end));
                    }
                    shape.leaves.push((kind, (start, end, slice.trim())));
                }
            }
        }
        shape
    }

    /// The containers around each of `points`, which are in order.
    fn around<'s>(&'s self, points: &'s [usize]) -> impl Iterator<Item = Vec<Container>> + 's {
        let mut next = self.containers.iter().peekable();
        let mut open: Vec<(Container, usize)> = Vec::new();
        points.iter().map(move |&at| {
            while let Some(&container) = next.next_if(|((_, start), _)| *start <= at) {
                open.push(container);
            }
            open.retain(|&(_, end)| at < end);
            open.iter().map(|&(container, _)| container).collect()
        })
    }

    /// The text of the paragraph holding the byte at `at`, if one does.
    fn paragraph(&self, at: usize) -> Option<&'a str> {
        let after = self.paragraphs.partition_point(|&(start, ..)| start <= at);
        let &(_, end, text) = self.paragraphs.get(after.checked_sub(1)?)?;
        (at < end).then_some(text)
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

        let shape = Shape::of(self, &text);
        // The first content of each line outside the table.
        let mut points = Vec::new();
        let mut at = 0;
        for row in lines_inclusive(&text) {
            let body = line_body(row);
            let content = body.trim_start_matches(|c: char| c.is_whitespace() || c == '>');
            if !content.is_empty() && (at + row.len() <= line || at >= end) {
                points.push(at + body.len() - content.len());
            }
            at += row.len();
        }
        let around: Vec<Vec<Container>> = shape.around(&points).collect();
        let held: HashSet<Container> = around.iter().flatten().copied().collect();
        // The table's own blocks are not among those that have to survive.
        let leaves: Vec<_> = shape
            .leaves
            .iter()
            .filter(|(_, (at, ..))| !(start..end).contains(at))
            .collect();

        tried.into_iter().find(|(removed, left)| {
            let mut edited = text.clone();
            edited.replace_range(removed.range(), left);
            let doc = Self::from(edited.as_str());
            let after = Shape::of(&doc, &edited);
            let (from, to) = (removed.start().get(), removed.end().get());
            let moved = |at: usize| {
                if at < from {
                    Some(at)
                } else {
                    (at >= to).then(|| at - to + from + left.len())
                }
            };
            let carried = |&(kind, at): &Container| moved(at).map(|at| (kind, at));

            let kept: HashSet<Container> = after.containers.iter().map(|&(c, _)| c).collect();
            // A marker left behind that makes no item is read as text, or part of a rule.
            let markers_left = found
                .iter()
                .map(|&marker| line + marker)
                .filter(|&marker| marker < from)
                .all(|marker| kept.contains(&(BlockKind::ListItem, marker)));
            if !markers_left {
                return false;
            }

            let known: HashSet<Container> = shape
                .containers
                .iter()
                .filter_map(|(c, _)| carried(c))
                .collect();
            // One that held only the table may go.
            let containers = kept.is_subset(&known)
                && shape.containers.iter().all(|&(c, until)| {
                    let only_the_table = c.1 <= start && start < until && !held.contains(&c);
                    only_the_table || carried(&c).is_some_and(|c| kept.contains(&c))
                });

            // A block around the table loses it, so its text is not the same.
            let same_leaves = leaves.len() == after.leaves.len()
                && leaves.iter().zip(&after.leaves).all(
                    |(&&(kind, (at, until, text)), &(now_kind, (now_at, _, now)))| {
                        let holds_table = at <= start && start < until;
                        kind == now_kind
                            && moved(at) == Some(now_at)
                            && (holds_table || text == now)
                    },
                );

            let paragraphs = shape.paragraphs.iter().all(|&(at, _, text)| {
                moved(at).is_some_and(|at| after.paragraph(at).is_none_or(|now| now == text))
            });

            let moved_points: Option<Vec<usize>> = points.iter().map(|&at| moved(at)).collect();
            containers
                && same_leaves
                && paragraphs
                && moved_points.is_some_and(|points| {
                    after
                        .around(&points)
                        .zip(&around)
                        .all(|(now, was)| now.into_iter().eq(was.iter().filter_map(carried)))
                })
        })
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

    /// Whether the byte at `at` is inside a quote or list item.
    pub(crate) fn in_container(&self, at: ByteOffset) -> bool {
        self.blocks().iter().any(|block| {
            matches!(block.kind(), BlockKind::BlockQuote | BlockKind::ListItem)
                && block.span().start() <= at
                && at < block.span().end()
        })
    }
}
