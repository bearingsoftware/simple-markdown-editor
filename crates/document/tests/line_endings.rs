//! New text takes the line ending around it, and existing endings stay (MDEDIT-248).
//!
//! In a source here, `^` is the caret, and a second `^` makes the two a selection.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_document::format::{Block, Inline};
use mdedit_document::{Document, Selection};
use mdedit_offsets::{ByteOffset, ByteSpan};
use proptest::prelude::*;

type Command = fn(&mut Document) -> bool;

fn marked(source: &str) -> Document {
    let marks: Vec<usize> = source
        .match_indices('^')
        .enumerate()
        .map(|(index, (at, _))| at - index)
        .collect();
    let mut doc = Document::from(source.replace('^', "").as_str());
    let anchor = ByteOffset::new(marks[0]);
    let head = ByteOffset::new(*marks.last().unwrap());
    doc.set_selection(Selection::new(anchor, head));
    doc
}

fn inside_crlf(text: &str, at: ByteOffset) -> bool {
    text[..at.get()].ends_with('\r') && text[at.get()..].starts_with('\n')
}

/// Runs `command` on each source, then undoes it.
fn check(command: Command, cases: &[(&str, &str)]) {
    for &(source, expected) in cases {
        let mut doc = marked(source);
        assert!(command(&mut doc), "nothing happened to {source:?}");
        let text = doc.to_string();
        assert_eq!(text, expected, "from {source:?}");
        for end in [doc.selection().anchor(), doc.selection().head()] {
            assert!(!inside_crlf(&text, end), "caret split a CRLF: {source:?}");
        }
        assert!(doc.undo());
        assert_eq!(doc.to_string(), source.replace('^', ""), "undo {source:?}");
    }
}

#[test]
fn a_fence_is_written_with_the_ending_around_it() {
    check(
        Document::toggle_fence,
        &[
            ("a\nb^\nc\n", "a\n```\nb\n```\nc\n"),
            ("a\r\nb^\r\nc\r\n", "a\r\n```\r\nb\r\n```\r\nc\r\n"),
            ("a\nb^\r\nc\n", "a\n```\r\nb\r\n```\r\nc\n"),
            ("a\nb^", "a\n```\nb\n```\n"),
            ("a\r\nb^", "a\r\n```\r\nb\r\n```\r\n"),
            // The last line has no ending, so the line before it says which.
            ("a\r\nb\nc^", "a\r\nb\n```\nc\n```\n"),
            // Each fence line follows the line it is written beside.
            ("^a\r\nb^\n", "```\r\na\r\nb\n```\n"),
            ("^", "```\n\n```\n"),
            ("a\rb^\rc\r", "a\r```\rb\r```\rc\r"),
            ("a\rb^", "a\r```\rb\r```\r"),
            ("a\rb^\nc\n", "a\r```\nb\n```\nc\n"),
        ],
    );
}

#[test]
fn a_fence_is_removed_with_its_own_lines() {
    check(
        Document::toggle_fence,
        &[
            ("```\nx^\n```\ny\n", "x\ny\n"),
            ("```\r\nx^\r\n```\r\ny\r\n", "x\r\ny\r\n"),
            ("```\r\nx^\n```\ny\r\n", "x\ny\r\n"),
            ("```\r\nx^\r\n```", "x\r\n"),
            ("```\r\nx^\r\n\r\n", "x\r\n\r\n"),
            ("```\rx^\r```\ry\r", "x\ry\r"),
            ("```\rx^\r```", "x\r"),
            // The empty line after would join the `\r` before the removed line.
            ("```\rx^\r```\n\ny", "x\n\ny"),
            ("a\r```\n\nx^\n```\n", "a\n\nx\n"),
        ],
    );
}

/// The block found here stops short of the next line, whose fence is not this one's to remove.
#[test]
fn removing_a_fence_leaves_the_next_blocks_fence() {
    check(
        Document::toggle_fence,
        &[(
            "|a|\na |^ b\n- ```^\n\n```\npara é",
            "|a|\na | b\n\n```\npara é",
        )],
    );
}

#[test]
fn a_rule_is_written_with_the_ending_around_it() {
    check(
        Document::insert_rule,
        &[
            ("a^\nb\n", "a\n\n---\n\nb\n"),
            ("a^\r\nb\r\n", "a\r\n\r\n---\r\n\r\nb\r\n"),
            ("a^\r\nb\n", "a\r\n\r\n---\r\n\r\nb\n"),
            ("a^", "a\n\n---\n"),
            ("x\r\na^", "x\r\na\r\n\r\n---\r\n"),
            // A blank line already there is not doubled, whichever way either line ends.
            ("a\r\n^\r\n", "a\r\n\r\n---\r\n"),
            ("a\n^\r\n", "a\n\r\n---\r\n"),
            ("a^\r\n\r\nb\r\n", "a\r\n\r\n---\r\n\r\nb\r\n"),
            ("a^\rb\r\n", "a\r\r---\r\rb\r\n"),
            ("a^\rb\r", "a\r\r---\r\rb\r"),
            ("a\r^\r", "a\r\r---\r"),
            ("x\ra^", "x\ra\r\r---\r"),
        ],
    );
}

#[test]
fn a_new_table_is_written_with_the_ending_around_it() {
    check(
        |doc| doc.insert_table(2, 2),
        &[
            (
                "a^\nb\n",
                "a\n\n|     |     |\n| --- | --- |\n|     |     |\n\nb\n",
            ),
            (
                "a^\r\nb\r\n",
                "a\r\n\r\n|     |     |\r\n| --- | --- |\r\n|     |     |\r\n\r\nb\r\n",
            ),
            (
                "a^\r\nb\n",
                "a\r\n\r\n|     |     |\r\n| --- | --- |\r\n|     |     |\r\n\r\nb\n",
            ),
            (
                "a^\r\n\r\nb\r\n",
                "a\r\n\r\n|     |     |\r\n| --- | --- |\r\n|     |     |\r\n\r\nb\r\n",
            ),
            (
                "a\r\n\r\n^",
                "a\r\n\r\n|     |     |\r\n| --- | --- |\r\n|     |     |\r\n",
            ),
            (
                "a^\rb\r",
                "a\r\r|     |     |\r| --- | --- |\r|     |     |\r\rb\r",
            ),
            // Both used to slice the rope inside the character.
            ("é^\n", "é\n\n|     |     |\n| --- | --- |\n|     |     |\n"),
            (
                "a^\né\n",
                "a\n\n|     |     |\n| --- | --- |\n|     |     |\n\né\n",
            ),
        ],
    );
}

#[test]
fn a_setext_heading_keeps_its_last_ending() {
    check(
        |doc| doc.set_block(Block::Heading(2)),
        &[
            ("Ti^tle\n===\nx\n", "## Title\nx\n"),
            ("Ti^tle\r\n===\r\nx\r\n", "## Title\r\nx\r\n"),
            ("Ti^tle\n===\r\nx\n", "## Title\r\nx\n"),
            ("One\r\nTw^o\r\n---\r\n", "## One Two\r\n"),
            ("Ti^tle\r\n===", "## Title"),
            ("Ti^tle\r===\rx\r", "## Title\rx\r"),
            ("One\rTw^o\r---\r", "## One Two\r"),
        ],
    );
}

#[test]
fn line_prefixes_leave_every_ending_alone() {
    check(
        |doc| doc.set_block(Block::Bullet),
        &[
            ("^a\nb^\n", "- a\n- b\n"),
            ("^a\r\nb^\r\n", "- a\r\n- b\r\n"),
            ("^a\r\nb^\n", "- a\r\n- b\n"),
            ("^a\rb^\r", "- a\r- b\r"),
            // Removing all a line holds must not leave its `\n` against the `\r` before.
            ("a\r\r- ^\nb\n", "a\n\n\nb\n"),
        ],
    );
    check(
        |doc| doc.set_block(Block::Ordered),
        &[
            ("^a\r\nb^\r\n", "1. a\r\n2. b\r\n"),
            ("^a\rb^\r", "1. a\r2. b\r"),
        ],
    );
    check(
        |doc| doc.set_block(Block::Task),
        &[
            ("^a\r\nb^\n", "- [ ] a\r\n- [ ] b\n"),
            ("^a\rb^\r", "- [ ] a\r- [ ] b\r"),
        ],
    );
    check(
        |doc| doc.set_block(Block::Heading(1)),
        &[("a^\r\nb\r\n", "# a\r\nb\r\n"), ("a^\rb\r", "# a\rb\r")],
    );
    check(
        Document::toggle_quote,
        &[
            ("^a\r\nb^\n", "> a\r\n> b\n"),
            ("^> a\r\n> b^\r\n", "a\r\nb\r\n"),
            ("^a\rb^\r", "> a\r> b\r"),
            ("^> a\r> b^\r", "a\rb\r"),
            ("a\r> ^\nb\n", "a\n\nb\n"),
        ],
    );
    check(
        Document::toggle_selected_tasks,
        &[
            ("^- [ ] a\r\n- [ ] b^\n", "- [x] a\r\n- [x] b\n"),
            ("^- [ ] a\r- [ ] b^\r", "- [x] a\r- [x] b\r"),
        ],
    );
    check(
        |doc| doc.toggle_task(ByteOffset::new(2)),
        &[("- [ ] a^\r\n", "- [x] a\r\n"), ("- [ ] a^\r", "- [x] a\r")],
    );
}

#[test]
fn inline_commands_write_no_ending() {
    check(
        |doc| doc.toggle_inline(Inline::Bold),
        &[
            ("a wo^rd\r\n", "a **word**\r\n"),
            ("a **wo^rd**\r\n", "a word\r\n"),
            ("a wo^rd\r", "a **word**\r"),
            ("a\r**^**\nb", "a\n\nb"),
        ],
    );
    check(
        |doc| doc.make_link(Some("u")),
        &[("wo^rd\r\n", "[word](u)\r\n"), ("wo^rd\r", "[word](u)\r")],
    );
    check(
        |doc| doc.replace_target("![a](b)"),
        &[("wo^rd\r\n", "![a](b)\r\n"), ("wo^rd\r", "![a](b)\r")],
    );
}

const LF: &str = "| a   |\n| --- |\n| ^c   |\n| e   |\n";
const CRLF: &str = "| a   |\r\n| --- |\r\n| ^c   |\r\n| e   |\r\n";
const MIXED: &str = "| a   |\r\n| --- |\n| ^c   |\r\n| e   |\n";
const OPEN: &str = "| a   |\r\n| --- |\n| ^c   |\r\n| e   |";
const MIXED_E: &str = "| a   |\r\n| --- |\n| c   |\r\n| ^e   |\n";
const OPEN_E: &str = "| a   |\r\n| --- |\n| c   |\r\n| ^e   |";

const CR: &str = "| a   |\r| --- |\r| ^c   |\r| e   |\r";
const CR_OPEN_E: &str = "| a   |\r| --- |\r| c   |\r| ^e   |";

#[test]
fn a_new_row_takes_the_ending_of_the_row_beside_it() {
    check(
        |doc| doc.insert_table_row(true),
        &[
            (LF, "| a   |\n| --- |\n| c   |\n|     |\n| e   |\n"),
            (
                CRLF,
                "| a   |\r\n| --- |\r\n| c   |\r\n|     |\r\n| e   |\r\n",
            ),
            (MIXED, "| a   |\r\n| --- |\n| c   |\r\n|     |\r\n| e   |\n"),
            (OPEN, "| a   |\r\n| --- |\n| c   |\r\n|     |\r\n| e   |"),
            (MIXED_E, "| a   |\r\n| --- |\n| c   |\r\n| e   |\n|     |\n"),
            (OPEN_E, "| a   |\r\n| --- |\n| c   |\r\n| e   |\r\n|     |"),
            // Below the header is below the delimiter, beside the header.
            ("| ^a   |\n| --- |\r\n", "| a   |\n| --- |\r\n|     |\n"),
            ("| ^a   |\r\n| --- |", "| a   |\r\n| --- |\r\n|     |"),
            (CR, "| a   |\r| --- |\r| c   |\r|     |\r| e   |\r"),
            (CR_OPEN_E, "| a   |\r| --- |\r| c   |\r| e   |\r|     |"),
            ("| ^a   |\r| --- |", "| a   |\r| --- |\r|     |"),
            // The new row is beside the header, but its `\r` would join the empty line's `\n`.
            ("| ^a   |\r| --- |\n\nb", "| a   |\r| --- |\n|     |\n\nb"),
        ],
    );
    check(
        |doc| doc.insert_table_row(false),
        &[
            (MIXED, "| a   |\r\n| --- |\n|     |\r\n| c   |\r\n| e   |\n"),
            (MIXED_E, "| a   |\r\n| --- |\n| c   |\r\n|     |\n| e   |\n"),
            (OPEN_E, "| a   |\r\n| --- |\n| c   |\r\n|     |\r\n| e   |"),
            (CR, "| a   |\r| --- |\r|     |\r| c   |\r| e   |\r"),
        ],
    );
}

#[test]
fn a_deleted_row_takes_only_its_own_ending() {
    check(
        Document::delete_table_row,
        &[
            (LF, "| a   |\n| --- |\n| e   |\n"),
            (CRLF, "| a   |\r\n| --- |\r\n| e   |\r\n"),
            (MIXED, "| a   |\r\n| --- |\n| e   |\n"),
            (MIXED_E, "| a   |\r\n| --- |\n| c   |\r\n"),
            (OPEN, "| a   |\r\n| --- |\n| e   |"),
            (OPEN_E, "| a   |\r\n| --- |\n| c   |"),
            ("| a   |\r\n| --- |\n| ^c   |", "| a   |\r\n| --- |"),
            (CR, "| a   |\r| --- |\r| e   |\r"),
            (CR_OPEN_E, "| a   |\r| --- |\r| c   |"),
            (
                "| a   |\r| --- |\r| c   |\r| ^e   |\n\nb",
                "| a   |\r| --- |\r| c   |\n\nb",
            ),
        ],
    );
}

#[test]
fn a_column_edit_keeps_every_rows_ending() {
    check(
        |doc| doc.insert_table_column(true),
        &[
            (
                CRLF,
                "| a   |     |\r\n| --- | --- |\r\n| c   |     |\r\n| e   |     |\r\n",
            ),
            (
                MIXED,
                "| a   |     |\r\n| --- | --- |\n| c   |     |\r\n| e   |     |\n",
            ),
            (
                OPEN,
                "| a   |     |\r\n| --- | --- |\n| c   |     |\r\n| e   |     |",
            ),
        ],
    );
    check(
        |doc| doc.insert_table_column(false),
        &[
            (
                MIXED,
                "|     | a   |\r\n| --- | --- |\n|     | c   |\r\n|     | e   |\n",
            ),
            (
                CR,
                "|     | a   |\r| --- | --- |\r|     | c   |\r|     | e   |\r",
            ),
        ],
    );
    check(
        Document::delete_table_column,
        &[
            (
                "| a   | b   |\r\n| --- | --- |\n| ^c   | d   |\r\n",
                "| b   |\r\n| --- |\n| d   |\r\n",
            ),
            (
                "| a   | b   |\r| --- | --- |\r| ^c   | d   |\r",
                "| b   |\r| --- |\r| d   |\r",
            ),
        ],
    );
}

#[test]
fn a_deleted_table_takes_its_whole_last_ending() {
    check(
        Document::delete_table,
        &[
            ("x\n\n| ^a |\n| - |\n\ny\n", "x\n\n\ny\n"),
            (
                "x\r\n\r\n| ^a |\r\n| - |\r\n\r\ny\r\n",
                "x\r\n\r\n\r\ny\r\n",
            ),
            ("x\r\n\r\n| ^a |\n| - |\r\n", "x\r\n\r\n"),
            ("| ^a |\r\n| - |", ""),
            ("| ^a |\n| - |\r", ""),
            ("x\r\r| ^a |\r| - |\r\ry\r", "x\r\r\ry\r"),
            // The empty line after would join the `\r` before the table.
            ("x\r\r| ^a |\r| - |\n\ny", "x\n\n\ny"),
        ],
    );
}

const BLOCKS: &[&str] = &[
    "para é\r\n",
    "a **b** `c`\r\n",
    "Title\r\n===\r\n",
    "two\r\nlines\r\n---\r\n",
    "- one\r\n- [ ] two\r\n",
    "> quoted\r\n",
    "```\r\ncode\r\n```\r\n",
    "```\r\nunclosed\r\n",
    "| a | b |\r\n|---|---|\r\n| c | d |\r\n",
    "| é |\r\n|---|\r\n",
    "\r\n",
    "last",
];

const COMMANDS: &[Command] = &[
    Document::toggle_fence,
    Document::insert_rule,
    |doc| doc.insert_table(2, 2),
    |doc| doc.insert_table_row(true),
    |doc| doc.insert_table_row(false),
    |doc| doc.insert_table_column(true),
    |doc| doc.insert_table_column(false),
    Document::delete_table_row,
    Document::delete_table_column,
    Document::delete_table,
    |doc| doc.set_block(Block::Heading(2)),
    |doc| doc.set_block(Block::Bullet),
    |doc| doc.set_block(Block::Ordered),
    |doc| doc.set_block(Block::Task),
    Document::toggle_quote,
    Document::toggle_selected_tasks,
    |doc| doc.toggle_inline(Inline::Bold),
    |doc| doc.toggle_inline(Inline::Italic),
    |doc| doc.toggle_inline(Inline::Strikethrough),
    |doc| doc.toggle_inline(Inline::Code),
    |doc| doc.make_link(None),
    |doc| doc.replace_target("[a](b)"),
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn no_command_writes_half_an_ending_into_a_crlf_document(
        blocks in prop::collection::vec(prop::sample::select(BLOCKS), 1..5),
        anchor in any::<prop::sample::Index>(),
        head in any::<prop::sample::Index>(),
        collapsed in any::<bool>(),
        command in 0..COMMANDS.len(),
    ) {
        let source = blocks.concat();
        // One line with no ending is not a CRLF document.
        prop_assume!(source.contains("\r\n"));
        let offsets: Vec<usize> = (0..=source.len())
            .filter(|&at| source.is_char_boundary(at))
            .collect();
        let head = ByteOffset::new(*head.get(&offsets));
        let anchor = if collapsed { head } else { ByteOffset::new(*anchor.get(&offsets)) };
        let mut doc = Document::from(source.as_str());
        doc.set_selection(Selection::new(anchor, head));

        let changed = COMMANDS[command](&mut doc);

        let text = doc.to_string();
        let rest = text.replace("\r\n", "");
        prop_assert!(!rest.contains(['\r', '\n']), "{text:?}");
        for end in [doc.selection().anchor(), doc.selection().head()] {
            let bytes = text.as_bytes();
            let at = end.get();
            prop_assert!(!(at > 0 && bytes.get(at - 1) == Some(&b'\r') && bytes.get(at) == Some(&b'\n')));
        }
        if changed {
            prop_assert!(doc.undo());
        }
        prop_assert_eq!(doc.to_string(), source);
    }
}

/// Lines of every construct, each then ended any of the three ways.
const LINES: &[&str] = &[
    "para é",
    "a **b** `c`",
    "Title",
    "===",
    "---",
    "- one",
    "- [ ] two",
    "- ",
    "> quoted",
    "> ",
    "```",
    "code",
    "| a | b |",
    "|---|---|",
    "| c | d |",
    "****",
    "",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// No command panics whatever ends the lines, and one undo puts every byte back. In a file of
    /// lone `\r`s none writes an `\n`.
    #[test]
    fn any_mix_of_endings_survives_every_command(
        lines in prop::collection::vec(
            (prop::sample::select(LINES), prop::sample::select(&["\n", "\r\n", "\r", ""][..])),
            1..8,
        ),
        only_cr in any::<bool>(),
        anchor in any::<prop::sample::Index>(),
        head in any::<prop::sample::Index>(),
        collapsed in any::<bool>(),
        command in 0..COMMANDS.len(),
    ) {
        let mut source = String::new();
        for (line, ending) in lines {
            source.push_str(line);
            source.push_str(if only_cr { "\r" } else { ending });
        }
        let offsets: Vec<usize> = (0..=source.len())
            .filter(|&at| source.is_char_boundary(at))
            .collect();
        let head = ByteOffset::new(*head.get(&offsets));
        let anchor = if collapsed { head } else { ByteOffset::new(*anchor.get(&offsets)) };
        let mut doc = Document::from(source.as_str());
        doc.set_selection(Selection::new(anchor, head));

        let changed = COMMANDS[command](&mut doc);

        if only_cr {
            prop_assert!(!doc.to_string().contains('\n'), "{:?}", doc.to_string());
        }
        for end in [doc.selection().anchor(), doc.selection().head()] {
            prop_assert!(!inside_crlf(&doc.to_string(), end));
        }
        if changed {
            prop_assert!(doc.undo());
        }
        prop_assert_eq!(doc.to_string(), source);
    }
}

/// The clamp is to the end of the last row, not past its ending.
#[test]
fn deleting_the_last_row_leaves_the_caret_on_the_one_before() {
    let mut doc = marked("| a   |\r\n| --- |\r\n| c   |\r\n| e  ^ |\r\n");
    assert!(doc.delete_table_row());
    let text = doc.to_string();
    assert_eq!(text, "| a   |\r\n| --- |\r\n| c   |\r\n");
    assert_eq!(doc.selection().head().get(), text.len() - 2);
}

/// The parser ends a row at a lone `\r`, so the table commands must as well: they used to panic
/// (MDEDIT-249).
#[test]
fn table_commands_split_rows_at_a_lone_cr() {
    let source = "| a   |\r| --- |\r| ^c   |\r| e   |";
    check(
        Document::delete_table_row,
        &[(source, "| a   |\r| --- |\r| e   |")],
    );
    for command in [
        |doc: &mut Document| doc.insert_table_row(true),
        |doc: &mut Document| doc.insert_table_row(false),
    ] {
        let mut doc = marked(source);
        assert!(command(&mut doc));
        assert_eq!(doc.table_at(ByteOffset::ZERO).unwrap().rows.len(), 4);
        assert!(doc.undo());
        assert_eq!(doc.to_string(), source.replace('^', ""));
    }
}

/// The one seam no command reaches: a single ending written over text that has a `\r` before it
/// and an `\n` after it.
#[test]
fn an_ending_never_joins_the_one_beside_it() {
    for (source, span, text, wanted) in [
        ("a\rb", (2, 2), "\n\n", "\r\r"),
        ("a\nb", (1, 1), "x\r\r", "x\n\n"),
        ("a\rx\nb", (2, 3), "\r", "\r\n"),
        ("a\rx\nb", (2, 3), "\n", "\r\n"),
        ("a\r\nb", (3, 3), "\n", "\n"),
        ("a\rb", (2, 2), "y\n", "y\n"),
    ] {
        let doc = Document::from(source);
        let span = ByteSpan::new(ByteOffset::new(span.0), ByteOffset::new(span.1));
        assert_eq!(doc.fit_endings(span, text), wanted, "{source:?} {text:?}");
    }
}

/// Counted against the same edit made in LF: whatever is written beside a `\r`, an `\n` or both,
/// no line is lost (MDEDIT-249).
#[test]
fn no_run_of_endings_written_over_a_span_loses_a_line() {
    let lf = |text: &str| text.replace("\r\n", "\n").replace('\r', "\n");
    let mut texts = vec![String::new()];
    for _ in 0..3 {
        let longer: Vec<String> = texts
            .iter()
            .flat_map(|text| {
                ["\r", "\n", "t\r", "t\n"]
                    .iter()
                    .map(move |next| format!("{text}{next}"))
            })
            .collect();
        for text in &longer {
            for (before, after) in [("a\r", "\nb"), ("a\r", "b"), ("a", "\nb")] {
                for text in [text.clone(), format!("{text}t")] {
                    let source = format!("{before}XX{after}");
                    let doc = Document::from(source.as_str());
                    let span = ByteSpan::new(
                        ByteOffset::new(before.len()),
                        ByteOffset::new(before.len() + 2),
                    );
                    let found = format!("{before}{}{after}", doc.fit_endings(span, &text));
                    let wanted = format!("{}{}{}", lf(before), lf(&text), lf(after));
                    assert_eq!(lf(&found), wanted, "{source:?} {text:?}");
                }
            }
        }
        texts = longer;
    }
}

/// The quote's depth is read off the delimiter row, which a lone `\r` must end too (MDEDIT-249).
#[test]
fn a_quoted_tables_rows_leave_out_the_quote_in_a_cr_file() {
    let cells = |source: &str| {
        let table = Document::from(source).table_at(ByteOffset::new(4)).unwrap();
        (0..table.rows.len())
            .map(|row| table.row_span(row).unwrap().slice(source).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(cells("> | a |\r> | - |\r> | b |\r"), [" a ", " b "]);
}
