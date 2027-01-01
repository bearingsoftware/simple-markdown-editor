//! Editing a table as a grid: rows and columns in and out, and the re-pad that follows (MDEDIT-128).
//!
//! Two things carry the weight here.
//!
//! **The bytes of each operation**, because a table is the one block this editor rewrites whole and
//! a rewrite that drops a pipe is a table that stops being a table.
//!
//! **One undo restores every byte**, including the re-pad. That is what keeps re-serializing the
//! block under the cursor inside `AGENTS.md`'s rule rather than an exception to it, so it is
//! property-tested rather than asserted once.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mdedit_document::table::Alignment;
use mdedit_document::{Document, Selection};
use mdedit_language::BlockKind;
use mdedit_offsets::ByteOffset;
use proptest::prelude::*;

const TABLE: &str = "| Keys   | Does |\n| ------ | ---- |\n| Ctrl+B | Bold |\n";

/// A document with the caret at the first byte of `needle`.
fn at(text: &str, needle: &str) -> Document {
    let mut doc = Document::from(text);
    let at = text.find(needle).expect("the needle is in the text");
    doc.set_selection(Selection::caret(ByteOffset::new(at)));
    doc
}

// ---- the model ----

#[test]
fn a_table_is_taken_apart_into_rows_and_cells() {
    let doc = at(TABLE, "Ctrl+B");
    let table = doc.table_at(doc.selection().head()).expect("in a table");

    assert_eq!(
        table.rows,
        vec![
            vec!["Keys".to_owned(), "Does".to_owned()],
            vec!["Ctrl+B".to_owned(), "Bold".to_owned()],
        ],
        "the delimiter row is not one of them"
    );
    assert_eq!(table.alignments, vec![Alignment::None, Alignment::None]);
}

#[test]
fn the_caret_knows_which_cell_it_is_in() {
    assert_eq!(at(TABLE, "Keys").caret_cell(), Some((0, 0)));
    assert_eq!(at(TABLE, "Does").caret_cell(), Some((0, 1)));
    assert_eq!(at(TABLE, "Ctrl+B").caret_cell(), Some((1, 0)));
    assert_eq!(at(TABLE, "Bold").caret_cell(), Some((1, 1)));
    assert_eq!(at("just prose\n", "prose").caret_cell(), None);
}

/// A row's span runs from just inside its first pipe to just before its last. The table starts
/// after prose, so a span counted from the wrong base lands on the wrong bytes.
#[test]
fn a_row_span_covers_its_cells_between_the_outer_pipes() {
    let source = format!("intro\n\n{TABLE}");
    let doc = at(&source, "Ctrl+B");
    let table = doc.table_at(doc.selection().head()).expect("in a table");
    let text = doc.to_string();

    assert_eq!(table.row_span(0).unwrap().slice(&text), " Keys   | Does ");
    assert_eq!(table.row_span(1).unwrap().slice(&text), " Ctrl+B | Bold ");
}

// ---- the operations ----

#[test]
fn a_row_is_inserted_below() {
    let mut doc = at(TABLE, "Ctrl+B");
    assert!(doc.insert_table_row(true));

    assert_eq!(
        doc.to_string(),
        "| Keys   | Does |\n| ------ | ---- |\n| Ctrl+B | Bold |\n|        |      |\n"
    );
}

#[test]
fn a_row_is_inserted_above() {
    let mut doc = at(TABLE, "Ctrl+B");
    assert!(doc.insert_table_row(false));

    assert_eq!(
        doc.to_string(),
        "| Keys   | Does |\n| ------ | ---- |\n|        |      |\n| Ctrl+B | Bold |\n"
    );
}

/// **A row above the header would become the header**, silently demoting the one that was written.
/// GFM has no table without a header, so there is nowhere honest to put it but below.
#[test]
fn a_row_asked_for_above_the_header_goes_below_it() {
    let mut doc = at(TABLE, "Keys");
    assert!(doc.insert_table_row(false));

    assert_eq!(
        doc.to_string(),
        "| Keys   | Does |\n| ------ | ---- |\n|        |      |\n| Ctrl+B | Bold |\n"
    );
}

#[test]
fn a_column_is_inserted_right() {
    let mut doc = at(TABLE, "Keys");
    assert!(doc.insert_table_column(true));

    assert_eq!(
        doc.to_string(),
        "| Keys   |     | Does |\n| ------ | --- | ---- |\n| Ctrl+B |     | Bold |\n"
    );
}

#[test]
fn a_column_is_inserted_left() {
    let mut doc = at(TABLE, "Does");
    assert!(doc.insert_table_column(false));

    assert_eq!(
        doc.to_string(),
        "| Keys   |     | Does |\n| ------ | --- | ---- |\n| Ctrl+B |     | Bold |\n"
    );
}

#[test]
fn a_row_is_deleted() {
    let mut doc = at(TABLE, "Ctrl+B");
    assert!(doc.delete_table_row());

    assert_eq!(doc.to_string(), "| Keys | Does |\n| ---- | ---- |\n");
}

/// Deleting the header would leave something that is not a table. A control labelled "delete row"
/// taking the whole table with it is not what anybody pressed it for — Delete Table is beside it.
#[test]
fn the_header_row_will_not_be_deleted_on_its_own() {
    let mut doc = at(TABLE, "Keys");
    assert!(!doc.delete_table_row());
    assert_eq!(doc.to_string(), TABLE, "and nothing moved");
}

#[test]
fn a_column_is_deleted() {
    let mut doc = at(TABLE, "Does");
    assert!(doc.delete_table_column());

    assert_eq!(doc.to_string(), "| Keys   |\n| ------ |\n| Ctrl+B |\n");
}

#[test]
fn the_last_column_will_not_be_deleted() {
    let mut doc = at("| a |\n| --- |\n| b |\n", "a");
    assert!(!doc.delete_table_column());
}

#[test]
fn the_table_is_deleted() {
    let mut doc = at(&format!("before\n\n{TABLE}\nafter\n"), "Ctrl+B");
    assert!(doc.delete_table());

    assert_eq!(doc.to_string(), "before\n\n\nafter\n");
}

#[test]
fn nothing_happens_outside_a_table() {
    let mut doc = at("just prose\n", "prose");
    assert!(!doc.insert_table_row(true));
    assert!(!doc.insert_table_column(true));
    assert!(!doc.delete_table_row());
    assert!(!doc.delete_table_column());
    assert!(!doc.delete_table());
    assert_eq!(doc.to_string(), "just prose\n");
}

// ---- the re-pad ----

/// The whole point of re-padding: a cell that outgrew its column widens the column in every row,
/// so the pipes line up in the file and not only on screen.
#[test]
fn widening_one_cell_re_pads_every_row() {
    // Written ragged, as a hand-edited table is: one cell far wider than its column.
    let source = "| a | b |\n| --- | --- |\n| a-much-longer-cell | b |\n";
    let mut doc = at(source, "a-much-longer-cell");
    assert!(doc.insert_table_row(true));

    let text = doc.to_string();
    let widths: Vec<usize> = text.lines().map(|line| line.chars().count()).collect();
    assert!(
        widths.windows(2).all(|pair| pair[0] == pair[1]),
        "every row is padded to the widest cell in its column:\n{text}"
    );
    assert!(
        // `b` goes to three, the narrowest a column may be written: `---` is the shortest delimiter
        // GFM accepts, so no column can be written narrower than its own dashes.
        text.starts_with("| a                  | b   |\n"),
        "and the column is as wide as that cell:\n{text}"
    );
}

/// **Alignment survives a re-pad.** Changing `:---` is out of scope for the controls, which makes
/// keeping it a requirement: a re-pad that dropped a colon would change how the table renders
/// everywhere else, with nobody having asked for it.
#[test]
fn column_alignment_survives_a_re_pad() {
    let source = "| a | b | c |\n| :-- | :-: | --: |\n| 1 | 2 | 3 |\n";
    let mut doc = at(source, "1");
    assert!(doc.insert_table_row(true));

    let delimiter = doc.to_string().lines().nth(1).unwrap().to_owned();
    assert_eq!(delimiter, "| :-- | :-: | --: |");
}

/// A `\|` is an escaped pipe inside a cell, not a cell boundary. Splitting on it would cut the cell
/// in half and the table would come back with a column nobody added.
#[test]
fn an_escaped_pipe_is_not_a_cell_boundary() {
    let source = "| a | b |\n| --- | --- |\n| x \\| y | z |\n";
    let doc = at(source, "x");
    let table = doc.table_at(doc.selection().head()).expect("in a table");

    assert_eq!(table.rows[1], vec!["x \\| y".to_owned(), "z".to_owned()]);
}

// ---- undo, and the invariant ----

#[test]
fn one_undo_takes_back_a_row_and_its_re_pad() {
    let mut doc = at(TABLE, "Ctrl+B");
    assert!(doc.insert_table_row(true));
    assert!(doc.undo());

    assert_eq!(doc.to_string(), TABLE);
}

proptest! {
    /// **One undo restores every byte, whatever the operation was.** The re-pad rewrites rows the
    /// user never touched, so undo restoring only the edit would leave the table changed — which is
    /// exactly the failure that would put this outside the byte-preservation rule.
    #[test]
    fn one_undo_takes_back_any_table_operation(which in 0_usize..5) {
        let mut doc = at(TABLE, "Ctrl+B");

        let did = match which {
            0 => doc.insert_table_row(true),
            1 => doc.insert_table_row(false),
            2 => doc.insert_table_column(true),
            3 => doc.delete_table_row(),
            _ => doc.delete_table_column(),
        };

        if did {
            prop_assert!(doc.undo());
        }
        prop_assert_eq!(doc.to_string(), TABLE);
    }

    /// **A table is still a table after any sequence of operations.** The one that catches a re-pad
    /// which loses a pipe: the parse has to still find a table, with every row holding the same
    /// number of cells as the header.
    #[test]
    fn a_table_survives_any_sequence_of_operations(
        operations in prop::collection::vec(0_usize..5, 1..8),
    ) {
        let mut doc = at(TABLE, "Ctrl+B");

        for operation in operations {
            match operation {
                0 => doc.insert_table_row(true),
                1 => doc.insert_table_row(false),
                2 => doc.insert_table_column(true),
                3 => doc.delete_table_row(),
                _ => doc.delete_table_column(),
            };
            // Back into the table, wherever the last operation left the caret.
            let text = doc.to_string();
            let head = ByteOffset::new(text.find("Keys").unwrap_or(0));
            doc.set_selection(Selection::caret(head));

            let table = doc.table_at(head).expect("it is still a table");
            let columns = table.columns();
            for row in &table.rows {
                prop_assert_eq!(
                    row.len(),
                    columns,
                    "every row keeps the header's cell count: {:?}",
                    table.rows
                );
            }
        }
    }
}

// ---- the edges ----

const TWO_TABLES: &str =
    "| a | b |\n|---|---|\n| 1 | 2 |\n\ntext\n\n| c | d |\n|---|---|\n| 3 | 4 |\n";

#[test]
fn a_caret_in_prose_beside_a_table_is_not_in_it() {
    let text = "line one\nline two\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nafter one\nafter two\n";
    for needle in ["line two", "after two"] {
        let doc = at(text, needle);
        assert!(doc.table_at(doc.selection().head()).is_none(), "{needle}");
        assert_eq!(doc.caret_cell(), None, "{needle}");
    }
    let doc = at(text, "1 |");
    assert!(doc.table_at(doc.selection().head()).is_some());
}

#[test]
fn the_cell_is_counted_within_its_own_table() {
    assert_eq!(at(TWO_TABLES, "4").caret_cell(), Some((1, 1)));
    assert_eq!(at(TWO_TABLES, "c").caret_cell(), Some((0, 0)));
    assert_eq!(at(TWO_TABLES, "3").caret_cell(), Some((1, 0)));
}

#[test]
fn deleting_a_column_from_the_second_of_two_tables_leaves_the_first_alone() {
    let mut doc = at(TWO_TABLES, "d");
    assert!(doc.delete_table_column());
    assert_eq!(
        doc.to_string(),
        "| a | b |\n|---|---|\n| 1 | 2 |\n\ntext\n\n| c   |\n| --- |\n| 3   |\n"
    );
}

/// A body row with fewer cells than the header has nothing in the column being removed.
#[test]
fn a_column_is_deleted_from_a_table_with_a_short_row() {
    let mut doc = at("| a | b | c |\n|---|---|---|\n| 1 | 2 |\n", "c");
    assert!(doc.delete_table_column());
    assert_eq!(
        doc.to_string(),
        "| a   | b   |\n| --- | --- |\n| 1   | 2   |\n"
    );
    assert!(doc.undo());
    assert_eq!(doc.to_string(), "| a | b | c |\n|---|---|---|\n| 1 | 2 |\n");
}

/// Runs `operation` with the caret in `needle` and returns the table as it then reads.
fn edited(source: &str, needle: &str, operation: impl FnOnce(&mut Document) -> bool) -> String {
    let mut doc = at(source, needle);
    assert!(
        operation(&mut doc),
        "the operation did nothing at {needle:?}"
    );
    doc.to_string()
}

/// A body row past the header's cell count is ignored by GFM, and must stay ignored after every
/// command: its extra cells sit after the last column, unpadded, and count towards no width. Row
/// three is short, beside it.
const LONG: &str = "| a | b |\n| --- | --- |\n| 1 | 2 | x | y |\n| 3 |\n";

#[test]
fn a_row_is_inserted_above_a_long_row() {
    assert_eq!(
        edited(LONG, "1", |doc| doc.insert_table_row(false)),
        "| a   | b   |\n| --- | --- |\n|     |     |\n| 1   | 2   | x | y |\n| 3   |     |\n"
    );
}

#[test]
fn a_row_is_inserted_below_a_long_row() {
    assert_eq!(
        edited(LONG, "1", |doc| doc.insert_table_row(true)),
        "| a   | b   |\n| --- | --- |\n| 1   | 2   | x | y |\n|     |     |\n| 3   |     |\n"
    );
}

#[test]
fn a_column_is_inserted_left_of_a_long_rows_cell() {
    assert_eq!(
        edited(LONG, "2", |doc| doc.insert_table_column(false)),
        "| a   |     | b   |\n| --- | --- | --- |\n| 1   |     | 2   | x | y |\n| 3   |     |     |\n"
    );
}

#[test]
fn a_column_is_inserted_right_of_a_long_rows_cell() {
    assert_eq!(
        edited(LONG, "2", |doc| doc.insert_table_column(true)),
        "| a   | b   |     |\n| --- | --- | --- |\n| 1   | 2   |     | x | y |\n| 3   |     |     |\n"
    );
}

#[test]
fn a_long_row_is_deleted() {
    assert_eq!(
        edited(LONG, "1", Document::delete_table_row),
        "| a   | b   |\n| --- | --- |\n| 3   |     |\n"
    );
}

#[test]
fn a_short_row_beside_a_long_one_is_deleted() {
    assert_eq!(
        edited(LONG, "3", Document::delete_table_row),
        "| a   | b   |\n| --- | --- |\n| 1   | 2   | x | y |\n"
    );
}

#[test]
fn a_column_is_deleted_past_a_long_rows_extra_cells_stay_after_the_last_column() {
    assert_eq!(
        edited(LONG, "2", Document::delete_table_column),
        "| a   |\n| --- |\n| 1   | x | y |\n| 3   |\n"
    );
    assert_eq!(
        edited(LONG, "1", Document::delete_table_column),
        "| b   |\n| --- |\n| 2   | x | y |\n|     |\n"
    );
}

/// A row with an extra cell wider than its column, an escaped pipe in an extra cell, and an empty
/// extra cell. The last column is the header's: `wider-extra` must not widen it.
const WIDE: &str = "| a | b |\n| --- | --- |\n| 1 | 2 | wider-extra | y\\|z |\n| 3 | 4 | |\n";

#[test]
fn extra_cells_wider_than_their_column_are_written_as_they_are() {
    assert_eq!(
        edited(WIDE, "1", |doc| doc.insert_table_row(true)),
        "| a   | b   |\n| --- | --- |\n| 1   | 2   | wider-extra | y\\|z |\n|     |     |\n| 3   | 4   |  |\n"
    );
    assert_eq!(
        edited(WIDE, "2", |doc| doc.insert_table_column(true)),
        "| a   | b   |     |\n| --- | --- | --- |\n| 1   | 2   |     | wider-extra | y\\|z |\n| 3   | 4   |     |  |\n"
    );
    assert_eq!(
        edited(WIDE, "b", Document::delete_table_column),
        "| a   |\n| --- |\n| 1   | wider-extra | y\\|z |\n| 3   |  |\n"
    );
}

#[test]
fn a_long_row_in_a_quote_keeps_its_prefix_and_its_extra_cells() {
    let quoted = "> | a | b |\n> | --- | --- |\n> | 1 | 2 | x | y |\n> | 3 |\n";
    assert_eq!(
        edited(quoted, "1", |doc| doc.insert_table_row(true)),
        "> | a   | b   |\n> | --- | --- |\n> | 1   | 2   | x | y |\n> |     |     |\n> | 3   |     |\n"
    );
    assert_eq!(
        edited(quoted, "2", Document::delete_table_column),
        "> | a   |\n> | --- |\n> | 1   | x | y |\n> | 3   |\n"
    );
}

/// A column inserted into an aligned table takes no alignment of its own, and the others keep theirs
/// wherever they now are.
#[test]
fn an_inserted_column_takes_no_alignment_and_the_others_keep_theirs() {
    assert_eq!(
        edited("| a | b |\n| :-- | --: |\n| 1 | 2 | x |\n", "a", |doc| {
            doc.insert_table_column(true)
        }),
        "| a   |     | b   |\n| :-- | --- | --: |\n| 1   |     | 2   | x |\n"
    );
}

/// The split trims a no-break or ideographic space that the parser reads as cell text, so the header
/// would look a column short to a command. Nothing is changed rather than a column being hidden.
#[test]
fn a_header_the_split_reads_shorter_than_the_parser_is_not_edited() {
    for space in ['\u{a0}', '\u{3000}'] {
        let source = format!("a |{space}\n--|--\n1 | 2\n");
        let mut doc = at(&source, "1");
        assert!(
            doc.table_at(doc.selection().head()).is_some(),
            "{space:?} still parses as a table"
        );
        assert!(!doc.insert_table_row(true), "{space:?}");
        assert!(!doc.insert_table_column(true), "{space:?}");
        assert!(!doc.delete_table_column(), "{space:?}");
        assert_eq!(doc.to_string(), source, "{space:?}");
    }
}

/// What stays keeps its own alignment, not the alignment of the column that went.
#[test]
fn the_alignment_goes_with_the_column() {
    let mut doc = at("| a | b |\n| :-- | --: |\n| 1 | 2 |\n", "a");
    assert!(doc.delete_table_column());
    let table = doc.table_at(ByteOffset::ZERO).expect("still a table");
    assert_eq!(table.alignments, vec![Alignment::Right]);
}

// ---- row spans come from the source (MDEDIT-212) ----

/// Every row's span, as text, from a caret in the table's last row, plus a check that each span is
/// inside the table.
fn row_texts(source: &str, needle: &str) -> Vec<String> {
    let doc = at(source, needle);
    let table = doc.table_at(doc.selection().head()).expect("in a table");
    let text = doc.to_string();
    (0..table.rows.len())
        .map(|row| {
            let span = table.row_span(row).expect("every row has a span");
            assert!(
                table.span.start() <= span.start() && span.end() <= table.span.end(),
                "row {row} lies outside the table"
            );
            span.slice(&text).to_owned()
        })
        .collect()
}

#[test]
fn an_unaligned_table_gives_each_row_its_own_bytes() {
    assert_eq!(
        row_texts("| a | b |\n| --- | --- |\n| longer | x |\n", "longer"),
        [" a | b ", " longer | x "]
    );
}

#[test]
fn non_ascii_cells_are_spanned_in_bytes() {
    assert_eq!(
        row_texts("intro\n\n| é | 漢字 |\n| - | - |\n| ü | b |\n", "ü"),
        [" é | 漢字 ", " ü | b "]
    );
}

#[test]
fn a_table_at_the_end_without_a_newline_is_spanned() {
    assert_eq!(
        row_texts("| a | b |\n| --- | --- |\n| longer | x |", "longer"),
        [" a | b ", " longer | x "]
    );
}

#[test]
fn rows_without_outer_pipes_are_spanned() {
    assert_eq!(
        row_texts("a | b\n--- | ---\nlonger | x\n", "longer"),
        ["a | b", "longer | x"]
    );
}

#[test]
fn an_escaped_pipe_is_not_an_outer_pipe() {
    assert_eq!(
        row_texts("| a | b |\n| --- | --- |\n| c \\| z | d \\|\n", "c \\|"),
        [" a | b ", " c \\| z | d \\|"]
    );
}

#[test]
fn a_ragged_row_is_spanned_by_its_own_line() {
    assert_eq!(
        row_texts("| a | b | c |\n| - | - | - |\n| x |\n", "x |"),
        [" a | b | c ", " x "]
    );
}

#[test]
fn crlf_line_endings_stay_out_of_the_span() {
    assert_eq!(
        row_texts("| a | b |\r\n| - | - |\r\n| longer | x |\r\n", "longer"),
        [" a | b ", " longer | x "]
    );
}

#[test]
fn a_table_in_a_quote_is_spanned_after_its_prefix() {
    assert_eq!(
        row_texts(
            "> | a | b |
> | - | - |
> | longer | x |
",
            "longer"
        ),
        [" a | b ", " longer | x "]
    );
}

#[test]
fn an_escaped_backslash_before_the_trailing_pipe_leaves_it_a_pipe() {
    assert_eq!(
        row_texts("| a | b |\n| - | - |\n| c | d \\\\|\n", "c |"),
        [" a | b ", " c | d \\\\"]
    );
}

#[test]
fn a_table_in_a_nested_quote_is_spanned_after_both_prefixes() {
    assert_eq!(
        row_texts(
            "> > | a | b |\n> > | - | - |\n> > | longer | x |\n",
            "longer"
        ),
        [" a | b ", " longer | x "]
    );
}

// ---- tables in quotes and list items (MDEDIT-254) ----

const COMMANDS: [fn(&mut Document) -> bool; 6] = [
    |doc| doc.insert_table_row(false),
    |doc| doc.insert_table_row(true),
    |doc| doc.insert_table_column(false),
    |doc| doc.insert_table_column(true),
    Document::delete_table_row,
    Document::delete_table_column,
];

/// A table somewhere, as the bytes around it. Lines are written `\n` and the test converts them.
struct Layout {
    /// Everything before the header's first pipe, its prefix included.
    before: &'static str,
    /// The delimiter's prefix, then each body row's, all different from one another where the
    /// container allows it.
    prefixes: [&'static str; 3],
    after: &'static str,
    /// What Delete Table leaves.
    deleted: &'static str,
}

const LAYOUTS: &[Layout] = &[
    Layout {
        before: "> ",
        prefixes: ["> ", ">  ", ">\t"],
        after: "\n",
        deleted: "> \n",
    },
    Layout {
        before: "out\n\n> in\n>\n> ",
        prefixes: ["> ", "> ", "> "],
        after: "\n>\n> tail\n\nout\n",
        deleted: "out\n\n> in\n>\n> \n>\n> tail\n\nout\n",
    },
    Layout {
        before: "> > ",
        prefixes: ["> > ", ">> ", "> >"],
        after: "\n> >\n> > tail\n",
        deleted: "> > \n> >\n> > tail\n",
    },
    Layout {
        before: ">",
        prefixes: [">", ">  ", ">"],
        after: "",
        deleted: ">",
    },
    Layout {
        before: "- para\n\n  ",
        prefixes: ["  ", "   ", "  "],
        after: "\n\n  more\n\nout\n",
        deleted: "- para\n\n  \n\n  more\n\nout\n",
    },
    Layout {
        before: "- ",
        prefixes: ["  ", "   ", "    "],
        after: "\n\n  more\n\nout\n",
        deleted: "- \n  more\n\nout\n",
    },
    Layout {
        before: "1. ",
        prefixes: ["   ", "    ", "   "],
        after: "\n2. next\n",
        deleted: "1. \n2. next\n",
    },
    Layout {
        before: "> - ",
        prefixes: [">   ", ">    ", ">   "],
        after: "\n>\n>   more\n> - next\n",
        deleted: "> - \n>   more\n> - next\n",
    },
    Layout {
        before: "- > ",
        prefixes: ["  > ", "  >  ", "  >"],
        after: "\n\n  more\n",
        deleted: "- > \n\n  more\n",
    },
    Layout {
        before: "- a\n\n  > ",
        prefixes: ["  > ", "  > ", "  > "],
        after: "",
        deleted: "- a\n\n  > ",
    },
    Layout {
        before: "-\n  ",
        prefixes: ["  ", "  ", "  "],
        after: "\n\n  more\n",
        deleted: "-\n  more\n",
    },
    Layout {
        before: "x\n\n  ",
        prefixes: [" ", "  ", "   "],
        after: "\n\ny\n",
        deleted: "x\n\n\ny\n",
    },
    Layout {
        before: "- a\n\nx\n\n",
        prefixes: ["", "", ""],
        after: "\n\ny",
        deleted: "- a\n\nx\n\n\ny",
    },
];

#[test]
fn every_operation_keeps_each_lines_container_prefix() {
    // Per command: the lines written, each with the source line whose prefix it keeps.
    let expected: [&[(usize, &str)]; 6] = [
        &[
            (0, "| a   | b   |"),
            (1, "| --- | --- |"),
            (1, "|     |     |"),
            (2, "| c   | d   |"),
            (3, "| e   | f   |"),
        ],
        &[
            (0, "| a   | b   |"),
            (1, "| --- | --- |"),
            (2, "| c   | d   |"),
            (2, "|     |     |"),
            (3, "| e   | f   |"),
        ],
        &[
            (0, "|     | a   | b   |"),
            (1, "| --- | --- | --- |"),
            (2, "|     | c   | d   |"),
            (3, "|     | e   | f   |"),
        ],
        &[
            (0, "| a   |     | b   |"),
            (1, "| --- | --- | --- |"),
            (2, "| c   |     | d   |"),
            (3, "| e   |     | f   |"),
        ],
        &[
            (0, "| a   | b   |"),
            (1, "| --- | --- |"),
            (3, "| e   | f   |"),
        ],
        &[
            (0, "| b   |"),
            (1, "| --- |"),
            (2, "| d   |"),
            (3, "| f   |"),
        ],
    ];

    for layout in LAYOUTS {
        for eol in ["\n", "\r\n", "\r"] {
            let ends = |text: &str| text.replace('\n', eol);
            let table = |lines: &[(usize, &str)]| {
                let lines: Vec<String> = lines
                    .iter()
                    .map(|&(from, line)| {
                        let prefix = from.checked_sub(1).map_or("", |at| layout.prefixes[at]);
                        format!("{prefix}{line}")
                    })
                    .collect();
                format!(
                    "{}{}{}",
                    ends(layout.before),
                    lines.join(eol),
                    ends(layout.after)
                )
            };
            let source = table(&[(0, "|a|b|"), (1, "|---|---|"), (2, "|c|d|"), (3, "|e|f|")]);

            for (command, lines) in COMMANDS.iter().zip(expected) {
                let mut doc = at(&source, "c|");
                assert!(command(&mut doc), "{source:?}");
                assert_eq!(doc.to_string(), table(lines), "from {source:?}");
                assert!(doc.undo());
                assert_eq!(doc.to_string(), source);
            }

            let mut doc = at(&source, "c|");
            assert!(doc.delete_table(), "{source:?}");
            assert_eq!(doc.to_string(), ends(layout.deleted), "from {source:?}");
            assert!(doc.undo());
            assert_eq!(doc.to_string(), source);
        }
    }
}

#[test]
fn deleting_a_table_leaves_the_text_around_it_where_it_was() {
    for (source, wanted) in [
        ("> |^a|\n> |---|\nafter\n", "> \nafter\n"),
        ("before\n\n> |^a|\n> |---|\n", "before\n\n> \n"),
        ("- |^a|\n  |---|\n", "- \n"),
        ("- |^a|\n  |---|\n\nout\n", "- \n\nout\n"),
        ("- |^a|\n  |---|\n  ## h\n", "- \n  ## h\n"),
        ("1) |^a|\n   |---|\n\n\n   more\n", "1) \n   more\n"),
        ("- x\n- |^a|\n  |---|\n\n- y\n", "- x\n- \n\n- y\n"),
        ("- - |^a|\n    |---|\n\n  out\n", "- - \n\n  out\n"),
        ("> -\n>   |^a|\n>   |---|\n>\n>   m\n", "> -\n>   m\n"),
        ("- [ ] |^a|\n  |---|\n\n  more\n", "- [ ] \n  more\n"),
        ("- [x] |^a|\n  |---|\n\n  - sub\n", "- [x] \n  - sub\n"),
        ("1. [X] |^a|\n   |---|\n\n   more\n", "1. [X] \n   more\n"),
        ("- [ ] |^a|\n  |---|\n", "- [ ] \n"),
        // The innermost item is the one whose marker is bare.
        ("- - |^a|\n    |---|\n\n    more\n", "- - \n    more\n"),
        // A tab-indented item's block starts on the line break before it.
        ("- w\n\t- |^a|\n\t  |---|\nout\n", "- w\n\t\nout\n"),
        (
            "- w\r\n\t- |^a|\r\n\t  |---|\r\nout\r\n",
            "- w\r\n\t\r\nout\r\n",
        ),
        // Here it starts on the quote's `>`.
        (
            ">\t- |^a|\n>\t  |---|\n>\t  \n>\t  > q\n",
            ">\t- \n>\t  > q\n",
        ),
        // A marker that no longer makes an item is read into the tight text above it.
        ("- p\n  + |^a|\n    |---|\n", "- p\n  \n"),
        // An empty line left here would become part of the code above.
        ("> + ```\n> |^a|\n> |---|\n", "> + ```\n"),
        // Footnotes and definitions hold the table in their own text.
        ("[^1]: |^a|\n    |---|\n", "[^1]: \n"),
        (
            "[^1]: - |^a|\n      |---|\n\n      more\n",
            "[^1]: - \n      more\n",
        ),
        ("[^1]: > |^a|\n    > |---|\n", "[^1]: > \n"),
        ("term\n: |^a|\n  |---|\n", "term\n: \n"),
        ("term\n: - |^a|\n    |---|\n", "term\n: - \n"),
        // No blank line follows, and the table's own lines still have to go whole.
        ("-\n  |^a|\n  |---|\n  - sub\n", "-\n  - sub\n"),
        // Two blank lines would put the quote outside the definition.
        ("x\n: |^a|\n  |---|\n  \n  > q\n", "x\n: \n  > q\n"),
        // Indented into a footnote or definition, the lines going whole would pull `p` into it.
        ("[^1]: q\n    |^a|\n    |-|\np\n", "[^1]: q\n    \np\n"),
        ("term\n: q\n\n  |^a|\n  |-|\np\n", "term\n: q\n\n  \np\n"),
        // Three markers left alone would be a thematic break.
        ("- - - - |^a|\n        |---|\n", "- - \n"),
        // The emptied marker would be read as part of the paragraph above, so it goes too.
        ("p\n- |^a|\n  |---|\n", "p\n\n"),
        ("p\n* |^a|\n  |---|\n", "p\n\n"),
        ("p\n+ |^a|\n  |---|\n", "p\n\n"),
        ("p\n1. |^a|\n   |---|\n", "p\n\n"),
        ("p\r- |^a|\r  |---|\n", "p\n\n"),
        ("- a\n  - |^a|\n    |---|\n", "- a\n  \n"),
        ("> p\n> - |^a|\n>   |---|\n", "> p\n> \n"),
    ] {
        let mut doc = at(&source.replace("|^a", "|a"), "a|");
        assert!(doc.delete_table(), "{source:?}");
        assert_eq!(doc.to_string(), wanted, "from {source:?}");
    }
}

#[test]
fn a_cell_may_begin_with_a_quote_marker() {
    let mut doc = at("> | a | b |\n> |---|---|\n> | > x | d |\n", "d");
    assert!(doc.insert_table_row(true));
    assert_eq!(
        doc.to_string(),
        "> | a   | b   |\n> | --- | --- |\n> | > x | d   |\n> |     |     |\n"
    );
}

#[test]
fn rows_without_outer_pipes_keep_their_prefix() {
    let mut doc = at("> - a | b\n>   --|--\n>   c | d\n", "c");
    assert!(doc.insert_table_row(true));
    assert_eq!(
        doc.to_string(),
        "> - | a   | b   |\n>   | --- | --- |\n>   | c   | d   |\n>   |     |     |\n"
    );
}

/// A line without the quote's marker ends the table there, so it is never rewritten.
#[test]
fn a_line_that_left_the_quote_is_left_alone() {
    let mut doc = at("> | a |\n> |---|\n| c |\n", "a");
    assert!(doc.insert_table_row(true));
    assert_eq!(doc.to_string(), "> | a   |\n> | --- |\n> |     |\n| c |\n");
}

/// The parser reads `\\|` as an escaped pipe and the split does not, so a rewrite would add a column.
#[test]
fn a_table_the_split_reads_differently_is_not_rewritten() {
    for source in [
        "| a | b |\n|---|---|\n| c \\\\| d | e |\n",
        "> | a | b |\n> |---|---|\n> | c | d \\\\| e |\n",
    ] {
        for command in COMMANDS {
            let mut doc = at(source, "c");
            assert!(!command(&mut doc), "{source:?}");
            assert_eq!(doc.to_string(), source);
            assert!(!doc.undo(), "no step was left");
        }
        let mut doc = at(source, "c");
        assert!(doc.caret_cell().is_some());
        assert!(doc.table_at(doc.selection().head()).is_some());
        assert!(
            doc.delete_table(),
            "removing it moves no text between cells"
        );
    }
}

/// The re-pad moves rows under the caret's byte, which can leave it among a prefix's markers.
#[test]
fn the_caret_is_never_left_in_a_prefix() {
    let source =
        "> > |aaaaaaaa|b|\n> > |------------------------|---|\n> >      |c|d|\n> >      |e|f|\n";
    for offset in 0..source.len() {
        for command in COMMANDS {
            let mut doc = Document::from(source);
            doc.set_selection(Selection::caret(ByteOffset::new(offset)));
            if !command(&mut doc) {
                continue;
            }
            let text = doc.to_string();
            let head = doc.selection().head().get();
            let line = text[..head].rfind('\n').map_or(0, |at| at + 1);
            let pipe = line + text[line..].find('|').unwrap_or(0);
            assert!(
                line == 0 || head >= pipe,
                "caret at {head} is in a prefix of {text:?}, from {offset}"
            );
        }
    }
}

/// Removing the marker would leave the rest of the item behind, and leaving it would eat the
/// paragraph above.
#[test]
fn a_table_that_cannot_be_taken_out_safely_stays() {
    for source in [
        "p\n- |a|\n  |---|\n\n  more\n",
        "- a\n  * |a|\n    |---|\n\n    more\n",
        "> p\n> - |a|\n>   |---|\n>\n>   more\n",
        // Emptied, the item would start further left and take in the line after it.
        "- - x\n -   |a|\n     |---|\n     - sub\n    - sub\n",
    ] {
        let mut doc = at(source, "a|");
        assert!(!doc.delete_table(), "{source:?}");
        assert_eq!(doc.to_string(), source);
        assert!(!doc.undo(), "no step was left");
    }
}

/// The blocks around the byte where `word` starts, outermost first, without the two kinds that
/// come and go as a list turns tight or loses an item.
fn around(doc: &Document, word: &str) -> Option<Vec<BlockKind>> {
    let at = doc.to_string().find(word)?;
    let blocks = doc
        .blocks()
        .iter()
        .filter(|block| block.span().start().get() <= at && at < block.span().end().get());
    Some(
        blocks
            .map(mdedit_language::Block::kind)
            .filter(|kind| !matches!(kind, BlockKind::Paragraph | BlockKind::List))
            .collect(),
    )
}

#[test]
fn deleting_a_table_keeps_every_other_blocks_kind_and_container() {
    // The table's first line up to its pipe, and the prefix of its other lines.
    let containers = [
        ("- ", "  "),
        ("* ", "  "),
        ("+ ", "  "),
        ("1. ", "   "),
        ("- [ ] ", "  "),
        ("- [x] ", "  "),
        ("1. [X] ", "   "),
        ("- - ", "    "),
        ("> ", "> "),
        ("> - ", ">   "),
        ("> - [ ] ", ">   "),
        ("- > ", "  > "),
    ];
    // `~` stands for the container's prefix on a following line.
    let following = [
        "",
        "\n~\n~more\n",
        "\n~\n~- sub\n",
        "\n~\n~2. sub\n",
        "\n~\n~```\n~code\n~```\n",
        "\n~\n~---\n~z\n",
        "\n~\n~## head\n",
        "\nout\n",
        "\n\nout\n",
    ];
    for (first, rest) in containers {
        let quote = if first.starts_with('>') { "> " } else { "" };
        for preceding in ["", "p\n", "p\n\n"] {
            let preceding = if preceding.is_empty() {
                String::new()
            } else {
                format!(
                    "{quote}{}",
                    preceding.replace("\n\n", &format!("\n{quote}\n"))
                )
            };
            for after in following {
                let after = after.replace('~', rest);
                let source = format!("{preceding}{first}|a|\n{rest}|---|{after}");
                let mut doc = at(&source, "a|");
                let original = at(&source, "a|");
                assert!(doc.caret_cell().is_some(), "a table in {source:?}");
                if !doc.delete_table() {
                    assert_eq!(doc.to_string(), source);
                    // Only an item with more in it, right under a paragraph, is refused.
                    assert!(
                        after.starts_with(&format!("\n{rest}")) && preceding.ends_with("p\n"),
                        "refused {source:?}"
                    );
                    continue;
                }
                assert_left_as_it_was(&original, &doc, &source);
            }
        }
    }
}

/// Every word outside the table is in the blocks it was in, and no block of a kind that text can
/// turn into has come or gone.
fn assert_left_as_it_was(original: &Document, doc: &Document, source: &str) {
    let text = doc.to_string();
    for word in [
        "w", "p\n", "p\r", "more", "sub", "sib", "code", "z\n", "head", "out",
    ] {
        let was = around(original, word);
        if was.is_some() {
            assert_eq!(
                around(doc, word),
                was,
                "{word:?}: {source:?} became {text:?}"
            );
        }
    }
    // A marker left under the paragraph without making an item is read as more of it.
    let paragraph = |doc: &Document| {
        let text = doc.to_string();
        let at = text.find("p\n").or_else(|| text.find("p\r"))?;
        doc.blocks()
            .iter()
            .filter(|block| block.kind() == BlockKind::Paragraph)
            .map(mdedit_language::Block::span)
            .find(|span| (span.start().get()..span.end().get()).contains(&at))
            .map(|span| span.slice(&text).trim().to_owned())
    };
    if let Some(now) = paragraph(doc) {
        // A tight item's paragraph has no block until the list turns loose, and anything read into
        // it would follow the `p`.
        match paragraph(original) {
            Some(was) => assert_eq!(now, was, "{source:?} became {text:?}"),
            None => assert!(now.ends_with('p'), "{source:?} became {text:?}"),
        }
    }
    for kind in [
        BlockKind::Heading(2),
        BlockKind::ThematicBreak,
        BlockKind::CodeBlock,
        BlockKind::BlockQuote,
    ] {
        let count = |doc: &Document| doc.blocks().iter().filter(|b| b.kind() == kind).count();
        assert_eq!(
            count(doc),
            count(original),
            "{kind:?}: {source:?} became {text:?}"
        );
    }
}

/// The lines of `source` that are not the two of the table at line `table_at` are in `text` in
/// order, each with its ending, and no other ending than `eol` is.
fn assert_lines_kept(source: &str, text: &str, eol: &str, table_at: usize) {
    let mut written = text.split_inclusive(eol);
    for (index, line) in source.split_inclusive(eol).enumerate() {
        let blank = line.trim_matches([' ', '\t', '>', '\r', '\n']).is_empty();
        if index == table_at || index == table_at + 1 || blank {
            continue;
        }
        assert!(
            written.any(|other| other == line),
            "{line:?}: {source:?} became {text:?}"
        );
    }
    let stray = text.replace(eol, "");
    assert!(!stray.contains(['\r', '\n']), "{source:?} became {text:?}");
}

/// Every `STRIDE`th combination is run, to keep the test quick. It shares no factor with how many
/// choices any part has, so every pair of choices still meets.
const STRIDE: usize = 17;

/// Every shape of list marker a table can follow, so that none is left to a list written by hand.
#[test]
fn deleting_a_table_after_any_marker_keeps_the_text_around_it() {
    // The outer container's marker, what carries it on to later lines, and the column that reaches.
    let outers = [
        ("", "", 0),
        ("> ", "> ", 2),
        (">\t", ">\t", 4),
        ("- ", "  ", 2),
        ("- - ", "    ", 4),
        ("- - - ", "      ", 6),
        ("- w\n\t", "\t", 4),
    ];
    let indents = ["", " ", "  ", "   "];
    let markers = ["-", "*", "+", "1.", "1)", "10."];
    let gaps = [" ", "  ", "   ", "\t"];
    let tasks = ["", "[ ] ", "[x] ", "[X] "];
    let eols = ["\n", "\r\n", "\r"];
    let sizes = [
        outers.len(),
        indents.len(),
        markers.len(),
        gaps.len(),
        tasks.len(),
        3,
        5,
        eols.len(),
    ];

    let mut tested = 0;
    for combination in (0..sizes.iter().product()).step_by(STRIDE) {
        let mut rest_of = combination;
        let [outer, indent, marker, gap, task, above, below, eol] = sizes.map(|size| {
            let choice = rest_of % size;
            rest_of /= size;
            choice
        });
        let (outer, carried, width) = outers[outer];
        let (indent, marker, gap) = (indents[indent], markers[marker], gaps[gap]);
        let (task, eol) = (tasks[task], eols[eol]);

        // Where the item's content starts, a tab running to the next fourth column.
        let column = width + indent.len() + marker.len();
        let column = if gap == "\t" {
            column / 4 * 4 + 4
        } else {
            column + gap.len()
        };
        let rest = format!("{carried}{}", " ".repeat(column - width));
        let blank = carried.trim_end();
        let preceding = match above {
            0 => outer.to_owned(),
            1 => format!("{outer}p\n{carried}"),
            _ => format!("{outer}p\n{blank}\n{carried}"),
        };
        let after = match below {
            0 => String::new(),
            1 => format!("\n{rest}\n{rest}more\n"),
            2 => format!("\n{rest}\n{rest}- sub\n"),
            3 => format!("\n{carried}{indent}{marker} sib\n"),
            _ => "\n\nout\n".to_owned(),
        };
        let first = format!("{preceding}{indent}{marker}{gap}{task}|a|");
        let delimiter = format!("{rest}|---|");
        let source = format!("{first}\n{delimiter}{after}").replace('\n', eol);

        let original = Document::from(source.as_str());
        if !original
            .blocks()
            .iter()
            .any(|b| b.kind() == BlockKind::Table)
        {
            continue;
        }
        tested += 1;
        let mut doc = at(&source, "a|");
        if !doc.delete_table() {
            assert_eq!(doc.to_string(), source);
            assert!(!doc.undo(), "no step was left");
            // The emptied marker line has to stay where the item goes on, and cannot right under
            // a paragraph, the tab outer's own `w` included. Where it is all dashes, a rule, it
            // has to stay for a sibling too.
            let under = above == 1 || (above == 0 && outer.contains('w'));
            let marks = format!("{outer}{indent}{marker}{task}").replace([' ', '\t'], "");
            let rule = marks.len() >= 3 && marks.bytes().all(|b| b == b'-');
            let goes_on = below == 1 || below == 2;
            assert!(
                (under && goes_on) || (rule && (goes_on || below == 3)),
                "refused {source:?}"
            );
            continue;
        }
        assert!(
            !doc.blocks().iter().any(|b| b.kind() == BlockKind::Table),
            "{source:?}"
        );
        assert_left_as_it_was(&original, &doc, &source);
        let table_at = preceding.matches('\n').count();
        assert_lines_kept(&source, &doc.to_string(), eol, table_at);
        assert!(doc.undo());
        assert_eq!(doc.to_string(), source);
    }
    assert_eq!(tested, 5_731);
}

/// Before the table, the prefix of its other lines, and after it.
const CONTAINERS: &[(&str, &str, &str)] = &[
    ("", "", "\n"),
    ("> ", "> ", "\n\nout\n"),
    ("> > ", ">> ", "\n> >\n> > tail\n"),
    (">", ">", ""),
    ("- ", "  ", "\n\nout\n"),
    ("1. ", "   ", "\n2. next\n"),
    ("> - ", ">   ", "\n"),
    ("- > ", "  > ", "\n"),
    ("- para\n\n  ", "  ", "\n\n  more\n"),
    ("x\n\n  ", " ", "\n"),
    ("- [ ] ", "  ", "\n\nout\n"),
    ("1. [x] ", "   ", "\n"),
];

/// A caret in the cell at `row` and `column`.
/// The cells the parser reads in the table, by row, trimmed. Extra cells are not among them.
fn parsed_cells(doc: &Document) -> Vec<Vec<String>> {
    let text = doc.to_string();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for block in doc.blocks() {
        match block.kind() {
            BlockKind::TableRow => rows.push(Vec::new()),
            BlockKind::TableCell => {
                if let Some(row) = rows.last_mut() {
                    row.push(block.span().slice(&text).trim().to_owned());
                }
            }
            _ => {}
        }
    }
    rows
}

fn enter(doc: &mut Document, row: usize, column: usize) {
    let found = (0..doc.to_string().len()).any(|offset| {
        doc.set_selection(Selection::caret(ByteOffset::new(offset)));
        doc.caret_cell() == Some((row, column))
    });
    assert!(found, "no cell {row},{column} in {:?}", doc.to_string());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn a_contained_table_survives_any_sequence_of_operations(
        container in prop::sample::select(CONTAINERS),
        eol in prop::sample::select(&["\n", "\r\n", "\r"][..]),
        columns in 1_usize..4,
        // Body rows may be shorter than the header, which GFM pads, or longer, whose extra cells GFM
        // ignores. Each is a count of cells.
        body in prop::collection::vec(1_usize..=5, 0..3),
        outer_pipes in any::<bool>(),
        operations in prop::collection::vec(
            (0..COMMANDS.len(), any::<prop::sample::Index>(), any::<prop::sample::Index>()),
            1..6,
        ),
    ) {
        let (before, prefix, after) = container;
        let (before, after) = (before.replace('\n', eol), after.replace('\n', eol));
        // A table of one column needs its outer pipes, or it is a setext heading.
        let outer = outer_pipes || columns == 1;
        // Extra cells are sometimes empty and sometimes hold an escaped pipe, which the split must not
        // cut at.
        let text = |row: usize, column: usize| match column {
            _ if row == 0 || column < columns => format!("v{row}{column}"),
            _ if column % 3 == 0 => String::new(),
            _ if column % 3 == 1 => format!("e{row}\\|{column}"),
            _ => format!("x{row}{column}"),
        };
        let mut model: Vec<Vec<String>> = std::iter::once(columns)
            .chain(body)
            .enumerate()
            .map(|(row, cells)| (0..cells).map(|column| text(row, column)).collect())
            .collect();
        // Without outer pipes a trailing empty cell reads as the pipe that ends the row, so it cannot
        // be written there.
        if !outer {
            for cells in &mut model {
                if let Some(last) = cells.last_mut().filter(|cell| cell.is_empty()) {
                    *last = "z".to_owned();
                }
            }
        }
        let line = |cells: &[String]| {
            let joined = cells.join("|");
            if outer { format!("|{joined}|") } else { joined }
        };
        let mut lines = vec![line(&model[0]), line(&vec!["---".to_owned(); columns])];
        lines.extend(model.iter().skip(1).map(|row| line(row)));
        let source = format!("{before}{}{after}", lines.join(&format!("{eol}{prefix}")));

        let mut doc = Document::from(source.as_str());
        let mut steps = 0;
        for (command, row, column) in operations {
            let row = row.index(model.len());
            // Only a cell the parser reads: a short row has no cell past its own end.
            let column = column.index(model[row].len().min(model[0].len()));
            enter(&mut doc, row, column);
            let did = COMMANDS[command](&mut doc);
            let allowed = match command {
                4 => row > 0,
                5 => model[0].len() > 1,
                _ => true,
            };
            prop_assert_eq!(did, allowed);
            if !did {
                continue;
            }
            steps += 1;
            match command {
                0 | 1 => {
                    let at = if command == 1 || row == 0 { row + 1 } else { row };
                    model.insert(at, vec![String::new(); model[0].len()]);
                }
                2 | 3 => {
                    let at = column + command - 2;
                    for cells in &mut model {
                        cells.insert(at.min(cells.len()), String::new());
                    }
                }
                4 => {
                    model.remove(row);
                }
                _ => {
                    for cells in &mut model {
                        if column < cells.len() {
                            cells.remove(column);
                        }
                    }
                }
            }
            // The re-rendered table pads every row to the header's count, as the parser reads it.
            let header = model[0].len();
            for cells in &mut model {
                cells.resize(cells.len().max(header), String::new());
            }

            let text = doc.to_string();
            prop_assert!(text.starts_with(&before) && text.ends_with(&after), "{:?}", text);
            let tables = doc.blocks().iter().filter(|b| b.kind() == BlockKind::Table).count();
            let parsed = doc.blocks().iter().filter(|b| b.kind() == BlockKind::TableRow).count();
            prop_assert_eq!((tables, parsed), (1, model.len()), "{:?}", &text);
            let table = doc.table_at(ByteOffset::new(before.len())).expect("a table");
            prop_assert_eq!(&table.rows, &model, "{:?}", &text);
            let header = model[0].len();
            let shown: Vec<Vec<String>> = model
                .iter()
                .map(|cells| cells[..header].to_vec())
                .collect();
            prop_assert_eq!(parsed_cells(&doc), shown, "{:?}", &text);
        }
        for _ in 0..steps {
            prop_assert!(doc.undo());
        }
        prop_assert_eq!(doc.to_string(), source);
    }
}

// ---- a table between blocks that meet without it (MDEDIT-262) ----

#[test]
fn a_table_that_holds_text_out_of_the_block_above_stays() {
    for source in [
        "- x\n\n|a|\n|-|\n\n  more\n",
        "[^1]: x\n\n|a|\n|-|\n\n    more\n",
        "t\n: d\n\n|a|\n|-|\n\n  more\n",
        "1. x\n\n|a|\n|-|\n\n   more\n",
        "- x\n  - y\n\n|a|\n|-|\n\n    more\n",
        "- x\n\n|a|\n|-|\n\n\tmore\n",
        "- x\r\n\r\n|a|\r\n|-|\r\n\r\n  more\r\n",
        "- x\r\r|a|\r|-|\r\r  more\r",
        "- x\n\n|a|\n|-|\n\n  - y\n",
        // An empty quote holds no text, and moves all the same.
        "- x\n\n|a|\n|-|\n\n  >\n",
        // The parser looks past a reference definition for the term of a `:`.
        "p\n\n|a|\n|-|\n\n[a]: /u\n\n: d\n",
    ] {
        let mut doc = at(source, "a|");
        assert!(!doc.delete_table(), "{source:?}");
        assert_eq!(doc.to_string(), source);
        assert!(!doc.undo(), "no step was left");
    }
}

#[test]
fn a_table_whose_going_moves_nothing_is_deleted() {
    for (source, wanted) in [
        ("- x\n\n|a|\n|-|\n\n- y\n", "- x\n\n\n- y\n"),
        ("1. x\n\n|a|\n|-|\n\n1. y\n", "1. x\n\n\n1. y\n"),
        ("- x\n\n|a|\n|-|\n\n - y\n", "- x\n\n\n - y\n"),
        ("- x\n\n|a|\n|-|\n\nmore\n", "- x\n\n\nmore\n"),
        ("p\n\n|a|\n|-|\n\n    code\n", "p\n\n\n    code\n"),
        ("|a|\n|-|\n\n  more\n", "\n  more\n"),
        ("- x\n\n|a|\n|-|\n", "- x\n\n"),
        // Indented code on both sides becomes one block, as two lists become neighbours.
        ("    c\n\n|a|\n|-|\n\n    d\n", "    c\n\n\n    d\n"),
        // Under a paragraph and over what cannot interrupt one, an empty line stays.
        ("p\n|a|\n|-|\n2. x\n", "p\n\n2. x\n"),
        ("p\n|a|\n|-|\n---\n", "p\n\n---\n"),
        ("p\n|a|\n|-|\n*\n", "p\n\n*\n"),
        ("p\r\n|a|\r\n|-|\r\n---\r\n", "p\r\n\r\n---\r\n"),
        ("p\r|a|\r|-|\r---\r", "p\r\r---\r"),
        // A no-break space is not a blank line, so the rule under the table would underline it.
        ("p\n\u{a0}\n|a|\n|-|\n---\n", "p\n\u{a0}\n\n---\n"),
        // Code further up is not joined to the code under the table.
        (
            "    a\n\ntext\n|a|\n|-|\n    # h\n",
            "    a\n\ntext\n\n    # h\n",
        ),
        (
            "    a\n\n***\n|a|\n|-|\n    # h\n",
            "    a\n\n***\n    # h\n",
        ),
        (
            "    a\n\n- i\n\np\n|a|\n|-|\n    # h\n",
            "    a\n\n- i\n\np\n\n    # h\n",
        ),
        (
            "    a\n\n> q\n\np\n|a|\n|-|\n    # h\n",
            "    a\n\n> q\n\np\n\n    # h\n",
        ),
        (
            "    a\n\n```\nf\n```\np\n|a|\n|-|\n    # h\n",
            "    a\n\n```\nf\n```\np\n\n    # h\n",
        ),
        // A `[` line that defines nothing is not checked.
        (
            "t\n: d\n\n|a|\n|-|\n\n[link](u) text\n",
            "t\n: d\n\n\n[link](u) text\n",
        ),
        ("t\n: d\n\n|a|\n|-|\n\n[x] text\n", "t\n: d\n\n\n[x] text\n"),
        (
            "t\n: d\n\n|a|\n|-|\n\n[^1] text\n",
            "t\n: d\n\n\n[^1] text\n",
        ),
        // Nor is code in a quote.
        (">     c\n\n|a|\n|-|\n\n    d\n", ">     c\n\n\n    d\n"),
    ] {
        let mut doc = at(source, "a|");
        assert!(doc.delete_table(), "{source:?}");
        assert_eq!(doc.to_string(), wanted, "from {source:?}");
        assert!(doc.undo());
        assert_eq!(doc.to_string(), source);
    }
}

/// The containers around the byte at `at`, each told apart by the first word in it.
fn held_by(doc: &Document, text: &str, at: usize) -> Vec<String> {
    const WORDS: [&str; 4] = ["Pp", "Qq", "Xx", "Yy"];
    doc.blocks()
        .iter()
        .filter(|b| (b.span().start().get()..b.span().end().get()).contains(&at))
        .filter(|b| {
            matches!(
                b.kind(),
                BlockKind::BlockQuote | BlockKind::ListItem | BlockKind::Other
            )
        })
        .map(|block| {
            let inside = block.span().slice(text);
            let first = WORDS
                .iter()
                .filter_map(|word| inside.find(word).map(|at| (at, *word)))
                .min()
                .map_or("", |(_, word)| word);
            format!("{:?} of {first}", block.kind())
        })
        .collect()
}

/// `placing` without the outermost level of a definition list. The parser keeps a paragraph that
/// follows one inside the list, in no definition, whether or not a table was ever between them.
fn outside_the_list(placing: Vec<String>) -> Vec<String> {
    placing
        .into_iter()
        .map(|entry| {
            entry
                .replacen("\"Other of Pp\", ", "", 1)
                .replace("[\"Other of Pp\"]", "[]")
        })
        .collect()
}

/// What is around each word outside the table, and around each block that can be told from a
/// paragraph, which a list loses on turning tight.
fn placing(text: &str) -> Vec<String> {
    let doc = Document::from(text);
    let kinds = |at: usize| -> Vec<BlockKind> {
        doc.blocks()
            .iter()
            .filter(|b| (b.span().start().get()..b.span().end().get()).contains(&at))
            .map(mdedit_language::Block::kind)
            .filter(|kind| matches!(kind, BlockKind::Heading(_) | BlockKind::CodeBlock))
            .collect()
    };
    let words = ["Pp", "Qq", "Xx", "Yy"].iter().filter_map(|word| {
        let at = text.find(word)?;
        Some(format!(
            "{word}: {:?} {:?}",
            kinds(at),
            held_by(&doc, text, at)
        ))
    });
    let mut blocks: Vec<String> = doc
        .blocks()
        .iter()
        .filter(|block| {
            !matches!(
                block.kind(),
                BlockKind::Paragraph
                    | BlockKind::List
                    | BlockKind::Table
                    | BlockKind::TableRow
                    | BlockKind::TableCell
            )
        })
        .map(|block| {
            // Some blocks start on the blanks or line break before them.
            let slice = block.span().slice(text);
            let at = block.span().start().get() + slice.len() - slice.trim_start().len();
            format!("{:?} in {:?}", block.kind(), held_by(&doc, text, at))
        })
        .collect();
    blocks.sort();
    words.chain(blocks).collect()
}

/// The column an indent of the generated text reaches.
fn width(indent: &str) -> usize {
    if indent == "\t" { 4 } else { indent.len() }
}

/// Whether `after`, indented by `indent`, would be somewhere else without a table between it and
/// `before`.
fn text_moves(before: &str, after: &str, indent: &str) -> bool {
    // The column text has to reach to be in the block above.
    let column = match before {
        "- Pp\n" | "- Pp\n  - Qq\n" | "Pp\n: Qq\n" | "    Pp\n\n- Qq\n" => Some(2),
        "1. Pp\n" => Some(3),
        "[^1]: Pp\n" => Some(4),
        _ => None,
    };
    let width = width(indent);
    let paragraph = matches!(before, "Pp\n" | "    Pp\n\nQq\n" | "Pp\n\u{a0}\n");
    let listed = before == "Pp\n: Qq\n";
    column.is_some_and(|column| width >= column)
        // A `:` makes a term of the paragraph above, past a reference definition too.
        || (paragraph && width < 4 && matches!(after, ": Xx" | "[r]: /u\n\n: Xx"))
        || (listed && after == ": Xx")
        // One space does not reach a definition, but the check takes the list it does reach for
        // a container.
        || (listed && indent == " " && after.starts_with("Xx"))
}

/// Whether the generated `source` still has its table of two lines, and in no container.
fn is_top_level_table(source: &str) -> bool {
    let doc = Document::from(source);
    let two_lines = |b: &&mdedit_language::Block| {
        let lines = b.span().slice(source).split(['\r', '\n']);
        b.kind() == BlockKind::Table && lines.filter(|line| !line.is_empty()).count() == 2
    };
    doc.blocks().iter().find(two_lines).is_some_and(|table| {
        !doc.blocks().iter().any(|b| {
            matches!(
                b.kind(),
                BlockKind::BlockQuote | BlockKind::ListItem | BlockKind::Other
            ) && b.span().start() <= table.span().start()
                && table.span().start() < b.span().end()
        })
    })
}

#[test]
fn deleting_a_top_level_table_moves_nothing() {
    let befores = [
        "",
        "Pp\n",
        "- Pp\n",
        "- Pp\n  - Qq\n",
        "1. Pp\n",
        "[^1]: Pp\n",
        "Pp\n: Qq\n",
        "> Pp\n",
        "    Pp\n",
        "    Pp\n\nQq\n",
        "    Pp\n\n- Qq\n",
        ">     Pp\n",
        "Pp\n\u{a0}\n",
    ];
    let afters = [
        "Xx",
        "- Xx",
        "2. Xx",
        "## Xx",
        "```\nXx\n```",
        "---",
        ": Xx",
        "Xx\n===",
        ">",
        "[r]: /u\n\n: Xx",
    ];
    let indents = ["", " ", "  ", "   ", "    ", "     ", "\t"];
    let mut tested = 0;
    // Every `stride`th shape is run, to keep the test quick. It shares no factor with how many
    // choices any part has.
    let (stride, mut combination) = (5, 0);
    for before in befores {
        for above in 0..3 {
            for after in afters {
                for below in 0..3 {
                    for (indent, eol) in indents
                        .iter()
                        .flat_map(|i| ["\n", "\r\n", "\r"].map(|e| (i, e)))
                    {
                        combination += 1;
                        if combination % stride != 0 {
                            continue;
                        }
                        let head = format!("{before}{}", "\n".repeat(above));
                        let tail: String = std::iter::once("\n".repeat(below))
                            .chain(after.lines().map(|line| format!("{indent}{line}\n")))
                            .collect();
                        let source = format!("{head}|a|\n|-|\n{tail}").replace('\n', eol);
                        if !is_top_level_table(&source) {
                            continue;
                        }
                        tested += 1;
                        let plain = format!("{head}{tail}").replace('\n', eol);
                        let listed = before == "Pp\n: Qq\n";
                        let placed = |text: &str| {
                            let placed = placing(text);
                            if listed {
                                outside_the_list(placed)
                            } else {
                                placed
                            }
                        };
                        let harmless = placed(&plain) == placed(&source);
                        let mut doc = at(&source, "a|");
                        let deleted = doc.delete_table();
                        assert_eq!(deleted, !text_moves(before, after, indent), "{source:?}");
                        if deleted {
                            let text = doc.to_string();
                            assert!(
                                !doc.blocks().iter().any(|b| b.kind() == BlockKind::Table),
                                "{source:?} became {text:?}"
                            );
                            let mut wanted = placed(&source);
                            // Code right above the table and code under it become one block.
                            if before == "    Pp\n" && width(indent) >= 4 {
                                let one = wanted.iter().position(|e| e == "CodeBlock in []");
                                wanted.remove(one.expect("two blocks of code"));
                            }
                            assert_eq!(placed(&text), wanted, "{source:?} to {text:?}");
                            if harmless {
                                assert_eq!(text, plain, "from {source:?}");
                            }
                        } else {
                            assert_eq!(doc.to_string(), source);
                            assert!(!doc.undo(), "no step was left");
                        }
                    }
                }
            }
        }
    }
    assert_eq!(tested, 3_520);
}

// ---- two tables sharing a byte (MDEDIT-263) ----

/// A document with the caret at byte `at`.
fn at_byte(text: &str, at: usize) -> Document {
    let mut doc = Document::from(text);
    doc.set_selection(Selection::caret(ByteOffset::new(at)));
    doc
}

/// A list item's table, then a top-level one that starts on the byte the first ends on.
const STACKED: &str = "- |a|\n  |-|\n|b|\n|-|\n";
/// Where the lower table starts, which is also where the upper one ends.
const SHARED: usize = 12;

#[test]
fn the_table_starting_on_a_shared_byte_is_the_one_in_charge() {
    for (at, cell) in [(SHARED, "b"), (SHARED + 1, "b"), (4, "a")] {
        let doc = at_byte(STACKED, at);
        let table = doc.table_at(doc.selection().head()).expect("in a table");
        assert_eq!(table.rows, vec![vec![cell.to_owned()]], "caret at {at}");
    }
    assert_eq!(at_byte(STACKED, SHARED + 1).caret_cell(), Some((0, 0)));
    assert_eq!(at_byte(STACKED, 4).caret_cell(), Some((0, 0)));
    let doc = at_byte(STACKED, 20);
    let table = doc.table_at(doc.selection().head()).expect("at its end");
    assert_eq!(table.rows, vec![vec!["b".to_owned()]]);
}

#[test]
fn delete_table_at_the_start_of_the_lower_table_keeps_the_upper() {
    for at in [SHARED, SHARED + 1] {
        let mut doc = at_byte(STACKED, at);
        assert!(doc.delete_table(), "caret at {at}");
        assert_eq!(doc.to_string(), "- |a|\n  |-|\n", "caret at {at}");
        assert!(doc.undo());
        assert_eq!(doc.to_string(), STACKED);
    }
}

#[test]
fn delete_table_in_the_upper_table_leaves_the_lower() {
    let mut doc = at_byte(STACKED, 4);
    assert!(doc.delete_table());
    assert_eq!(doc.to_string(), "- \n|b|\n|-|\n");
    assert!(doc.undo());
    assert_eq!(doc.to_string(), STACKED);
}

#[test]
fn delete_table_at_the_end_of_the_lower_table_removes_it() {
    let mut doc = at_byte(STACKED, 20);
    assert!(doc.delete_table());
    assert_eq!(doc.to_string(), "- |a|\n  |-|\n");
}

#[test]
fn a_row_span_comes_from_the_table_the_caret_is_in() {
    let doc = at_byte(STACKED, SHARED);
    let table = doc.table_at(doc.selection().head()).expect("in a table");
    let span = table.row_span(0).expect("a header");
    assert_eq!(doc.rope().byte_slice(span.range()).to_string(), "b");
}

#[test]
fn a_quote_table_then_a_top_level_table_is_acted_on_by_the_lower_one() {
    let source = "> |a|\n> |-|\n|b|\n|-|\n";
    let mut doc = at_byte(source, 14);
    assert!(doc.delete_table());
    assert_eq!(doc.to_string(), "> |a|\n> |-|\n");
    assert!(doc.undo());
    assert_eq!(doc.to_string(), source);
}

#[test]
fn a_crlf_stacked_pair_is_acted_on_by_the_lower_one() {
    let source = "- |a|\r\n  |-|\r\n|b|\r\n|-|\r\n";
    let mut doc = at_byte(source, 14);
    assert!(doc.delete_table());
    assert_eq!(doc.to_string(), "- |a|\r\n  |-|\r\n");
}

#[test]
fn a_table_alone_at_its_very_end_is_still_its_table() {
    for source in ["|a|\n|-|\n", "|a|\n|-|"] {
        let mut doc = at_byte(source, source.len());
        assert!(doc.table_at(doc.selection().head()).is_some(), "{source:?}");
        assert!(doc.delete_table(), "{source:?}");
        assert_eq!(doc.to_string(), "", "{source:?}");
    }
}

/// A table command, as the document exposes it.
type Operation = fn(&mut Document) -> bool;

/// Each operation in the order the stacked-table matrix expects them.
const OPERATIONS: [(&str, Operation); 6] = [
    ("row below", |doc| doc.insert_table_row(true)),
    ("row above", |doc| doc.insert_table_row(false)),
    ("column right", |doc| doc.insert_table_column(true)),
    ("column left", |doc| doc.insert_table_column(false)),
    ("delete row", |doc| doc.delete_table_row()),
    ("delete column", |doc| doc.delete_table_column()),
];

/// Runs each operation with the caret at `at`, and checks its bytes and that one undo restores them.
/// `None` is an operation that must do nothing.
fn each_operation(source: &str, at: usize, expected: [Option<&str>; 6]) {
    for ((name, operation), wanted) in OPERATIONS.into_iter().zip(expected) {
        let mut doc = at_byte(source, at);
        if let Some(text) = wanted {
            assert!(operation(&mut doc), "{name} at {at} in {source:?}");
            assert_eq!(doc.to_string(), text, "{name} at {at} in {source:?}");
            assert!(doc.undo(), "{name} at {at}");
            assert_eq!(doc.to_string(), source, "{name} undone at {at}");
        } else {
            assert!(!operation(&mut doc), "{name} at {at} in {source:?}");
            assert_eq!(doc.to_string(), source, "{name} at {at} in {source:?}");
        }
    }
}

#[test]
fn a_table_stacked_on_another_is_edited_as_its_own() {
    // A list item's table, then a top-level one. The lower table's cell `c` is at byte 25, and the
    // upper table's last cell ends at byte 4.
    let lower_c = [
        Some("- |a|\n  |-|\n| b   | x   |\n| --- | --- |\n| c   | y   |\n|     |     |\n"),
        Some("- |a|\n  |-|\n| b   | x   |\n| --- | --- |\n|     |     |\n| c   | y   |\n"),
        Some("- |a|\n  |-|\n| b   |     | x   |\n| --- | --- | --- |\n| c   |     | y   |\n"),
        Some("- |a|\n  |-|\n|     | b   | x   |\n| --- | --- | --- |\n|     | c   | y   |\n"),
        Some("- |a|\n  |-|\n| b   | x   |\n| --- | --- |\n"),
        Some("- |a|\n  |-|\n| x   |\n| --- |\n| y   |\n"),
    ];
    let upper_a = [
        Some("- | a   |\n  | --- |\n  |     |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("- | a   |\n  | --- |\n  |     |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("- | a   |     |\n  | --- | --- |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("- |     | a   |\n  | --- | --- |\n|b|x|\n|-|-|\n|c|y|\n"),
        None,
        None,
    ];
    each_operation("- |a|\n  |-|\n|b|x|\n|-|-|\n|c|y|\n", 25, lower_c);
    each_operation("- |a|\n  |-|\n|b|x|\n|-|-|\n|c|y|\n", 4, upper_a);
}

#[test]
fn a_quote_table_stacked_on_a_top_level_one_is_edited_as_its_own() {
    let source = "> |a|\n> |-|\n|b|x|\n|-|-|\n|c|y|\n";
    let lower_c = [
        Some("> |a|\n> |-|\n| b   | x   |\n| --- | --- |\n| c   | y   |\n|     |     |\n"),
        Some("> |a|\n> |-|\n| b   | x   |\n| --- | --- |\n|     |     |\n| c   | y   |\n"),
        Some("> |a|\n> |-|\n| b   |     | x   |\n| --- | --- | --- |\n| c   |     | y   |\n"),
        Some("> |a|\n> |-|\n|     | b   | x   |\n| --- | --- | --- |\n|     | c   | y   |\n"),
        Some("> |a|\n> |-|\n| b   | x   |\n| --- | --- |\n"),
        Some("> |a|\n> |-|\n| x   |\n| --- |\n| y   |\n"),
    ];
    let upper_a = [
        Some("> | a   |\n> | --- |\n> |     |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("> | a   |\n> | --- |\n> |     |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("> | a   |     |\n> | --- | --- |\n|b|x|\n|-|-|\n|c|y|\n"),
        Some("> |     | a   |\n> | --- | --- |\n|b|x|\n|-|-|\n|c|y|\n"),
        None,
        None,
    ];
    each_operation(source, 25, lower_c);
    each_operation(source, 4, upper_a);
}

#[test]
fn sibling_item_tables_are_edited_as_their_own() {
    let source = "- |a|\n  |-|\n- |b|x|\n  |-|-|\n  |c|y|\n";
    let lower_c = [
        Some("- |a|\n  |-|\n- | b   | x   |\n  | --- | --- |\n  | c   | y   |\n  |     |     |\n"),
        Some("- |a|\n  |-|\n- | b   | x   |\n  | --- | --- |\n  |     |     |\n  | c   | y   |\n"),
        Some("- |a|\n  |-|\n- | b   |     | x   |\n  | --- | --- | --- |\n  | c   |     | y   |\n"),
        Some("- |a|\n  |-|\n- |     | b   | x   |\n  | --- | --- | --- |\n  |     | c   | y   |\n"),
        Some("- |a|\n  |-|\n- | b   | x   |\n  | --- | --- |\n"),
        Some("- |a|\n  |-|\n- | x   |\n  | --- |\n  | y   |\n"),
    ];
    let upper_a = [
        Some("- | a   |\n  | --- |\n  |     |\n- |b|x|\n  |-|-|\n  |c|y|\n"),
        Some("- | a   |\n  | --- |\n  |     |\n- |b|x|\n  |-|-|\n  |c|y|\n"),
        Some("- | a   |     |\n  | --- | --- |\n- |b|x|\n  |-|-|\n  |c|y|\n"),
        Some("- |     | a   |\n  | --- | --- |\n- |b|x|\n  |-|-|\n  |c|y|\n"),
        None,
        None,
    ];
    each_operation(source, 31, lower_c);
    each_operation(source, 4, upper_a);
}

#[test]
fn a_crlf_stacked_pair_is_edited_as_its_own() {
    let source = "- |a|\r\n  |-|\r\n|b|x|\r\n|-|-|\r\n|c|y|\r\n";
    let lower_c = [
        Some(
            "- |a|\r\n  |-|\r\n| b   | x   |\r\n| --- | --- |\r\n| c   | y   |\r\n|     |     |\r\n",
        ),
        Some(
            "- |a|\r\n  |-|\r\n| b   | x   |\r\n| --- | --- |\r\n|     |     |\r\n| c   | y   |\r\n",
        ),
        Some(
            "- |a|\r\n  |-|\r\n| b   |     | x   |\r\n| --- | --- | --- |\r\n| c   |     | y   |\r\n",
        ),
        Some(
            "- |a|\r\n  |-|\r\n|     | b   | x   |\r\n| --- | --- | --- |\r\n|     | c   | y   |\r\n",
        ),
        Some("- |a|\r\n  |-|\r\n| b   | x   |\r\n| --- | --- |\r\n"),
        Some("- |a|\r\n  |-|\r\n| x   |\r\n| --- |\r\n| y   |\r\n"),
    ];
    let upper_a = [
        Some("- | a   |\r\n  | --- |\r\n  |     |\r\n|b|x|\r\n|-|-|\r\n|c|y|\r\n"),
        Some("- | a   |\r\n  | --- |\r\n  |     |\r\n|b|x|\r\n|-|-|\r\n|c|y|\r\n"),
        Some("- | a   |     |\r\n  | --- | --- |\r\n|b|x|\r\n|-|-|\r\n|c|y|\r\n"),
        Some("- |     | a   |\r\n  | --- | --- |\r\n|b|x|\r\n|-|-|\r\n|c|y|\r\n"),
        None,
        None,
    ];
    each_operation(source, 29, lower_c);
    each_operation(source, 4, upper_a);
}

#[test]
fn a_padded_cell_at_the_end_of_a_table_is_the_caret_cell() {
    // (source, caret, row below, column right). Each caret is in the padded cell, at (1, 1).
    let cases = [
        (
            "a|b\n-|-\nc|",
            10,
            "| a   | b   |\n| --- | --- |\n| c   |     |\n|     |     |",
            "| a   | b   |     |\n| --- | --- | --- |\n| c   |     |     |",
        ),
        (
            "|a|b|\n|-|-|\n||",
            14,
            "| a   | b   |\n| --- | --- |\n|     |     |\n|     |     |",
            "| a   | b   |     |\n| --- | --- | --- |\n|     |     |     |",
        ),
        (
            "- |a|b|\n  |-|-|\n  |c|",
            21,
            "- | a   | b   |\n  | --- | --- |\n  | c   |     |\n  |     |     |",
            "- | a   | b   |     |\n  | --- | --- | --- |\n  | c   |     |     |",
        ),
        (
            "> |a|b|\r\n> |-|-|\r\n> |c\r\n",
            24,
            "> | a   | b   |\r\n> | --- | --- |\r\n> | c   |     |\r\n> |     |     |\r\n",
            "> | a   | b   |     |\r\n> | --- | --- | --- |\r\n> | c   |     |     |\r\n",
        ),
    ];
    for (source, at, row, column) in cases {
        let doc = at_byte(source, at);
        assert_eq!(doc.caret_cell(), Some((1, 1)), "{source:?}");
        let mut doc = at_byte(source, at);
        assert!(doc.insert_table_row(true), "{source:?}");
        assert_eq!(doc.to_string(), row, "{source:?}");
        let mut doc = at_byte(source, at);
        assert!(doc.insert_table_column(true), "{source:?}");
        assert_eq!(doc.to_string(), column, "{source:?}");
    }
}

#[test]
fn a_caret_on_a_shared_byte_is_in_no_cell_as_a_lone_table_is_not() {
    let lone = "|b|\n|-|\n";
    let doc = at_byte(lone, 0);
    assert!(doc.table_at(doc.selection().head()).is_some());
    assert_eq!(doc.caret_cell(), None);

    let doc = at_byte(STACKED, SHARED);
    assert!(doc.table_at(doc.selection().head()).is_some());
    assert_eq!(doc.caret_cell(), None);
}
