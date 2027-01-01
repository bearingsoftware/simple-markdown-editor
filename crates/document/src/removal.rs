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

/// A quote or list item, and where it starts in the text.
type Container = (BlockKind, usize);

/// What a parse says is in a text, and where.
struct Shape {
    /// Each quote and list item, outermost first, with the byte after it.
    containers: Vec<(Container, usize)>,
    /// Every other block but a paragraph, which a list loses on turning tight, and a list, which
    /// its items stand for.
    leaves: Vec<(BlockKind, usize, String)>,
    paragraphs: Vec<(usize, usize, String)>,
}

impl Shape {
    fn of(doc: &Document, text: &str) -> Self {
        let mut shape = Self {
            containers: Vec::new(),
            leaves: Vec::new(),
            paragraphs: Vec::new(),
        };
        for block in doc.blocks() {
            let (start, end) = (block.span().start().get(), block.span().end().get());
            let slice = block.span().slice(text);
            // The parser starts some blocks on the blanks, `>` or line break before them.
            let content =
                |skip: fn(char) -> bool| start + slice.len() - slice.trim_start_matches(skip).len();
            let blank: fn(char) -> bool = char::is_whitespace;
            match block.kind() {
                BlockKind::ListItem => {
                    let at = content(|c| c.is_whitespace() || c == '>');
                    shape.containers.push(((block.kind(), at), end));
                }
                BlockKind::BlockQuote => {
                    shape.containers.push(((block.kind(), content(blank)), end));
                }
                BlockKind::Paragraph => {
                    shape
                        .paragraphs
                        .push((content(blank), end, slice.trim().to_owned()));
                }
                BlockKind::List | BlockKind::TableRow | BlockKind::TableCell => {}
                kind => shape
                    .leaves
                    .push((kind, content(blank), slice.trim().to_owned())),
            }
        }
        shape
    }

    /// The containers around each of `points`, which are in order.
    fn around(&self, points: &[usize]) -> Vec<Vec<Container>> {
        let mut next = self.containers.iter().peekable();
        let mut open: Vec<(Container, usize)> = Vec::new();
        points
            .iter()
            .map(|&at| {
                while let Some(&container) = next.next_if(|((_, start), _)| *start <= at) {
                    open.push(container);
                }
                open.retain(|&(_, end)| at < end);
                open.iter().map(|&(container, _)| container).collect()
            })
            .collect()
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
        at += marker.max(rest.chars().next().map_or(1, char::len_utf8));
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
            if found.is_empty() {
                tried.push(self.line_removal(span(line, next)));
            }
        }
        tried.extend(
            found
                .iter()
                .rev()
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
        let around = shape.around(&points);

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
            let known: HashSet<Container> = shape
                .containers
                .iter()
                .filter_map(|(c, _)| carried(c))
                .collect();
            // One that held only the table may go.
            let held: HashSet<Container> = around.iter().flatten().copied().collect();
            let containers = kept.is_subset(&known)
                && shape.containers.iter().all(|&(c, until)| {
                    let only_the_table = c.1 <= start && start < until && !held.contains(&c);
                    only_the_table || carried(&c).is_some_and(|c| kept.contains(&c))
                });

            let moved_points: Option<Vec<usize>> = points.iter().map(|&at| moved(at)).collect();
            let lines = moved_points.is_some_and(|points| {
                after.around(&points).into_iter().eq(around
                    .iter()
                    .map(|chain| chain.iter().filter_map(carried).collect::<Vec<_>>()))
            });

            let leaves = shape
                .leaves
                .iter()
                .filter(|(_, at, _)| !(start..end).contains(at))
                .map(|(kind, at, text)| moved(*at).map(|at| (*kind, at, text.clone())))
                .eq(after.leaves.iter().cloned().map(Some));

            let paragraphs = shape.paragraphs.iter().all(|(at, _, text)| {
                moved(*at).is_some_and(|at| {
                    after
                        .paragraphs
                        .iter()
                        .find(|(first, until, _)| (*first..*until).contains(&at))
                        .is_none_or(|(_, _, now)| now == text)
                })
            });

            // A marker left behind that makes no item is read as text, or part of a rule.
            let markers_left = found
                .iter()
                .map(|&marker| line + marker)
                .filter(|&marker| marker < from)
                .all(|marker| kept.contains(&(BlockKind::ListItem, marker)));

            containers && lines && leaves && paragraphs && markers_left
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
