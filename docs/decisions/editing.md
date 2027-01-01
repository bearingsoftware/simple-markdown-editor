# Editing — words, inline formatting and undo

What a word is, how a delimiter is taken off without a regular expression, and where an undo group breaks.

Decisions and known gaps, one entry each, mostly named for the ticket that produced them. Moved
out of `AGENTS.md` when it passed 100 KB — see [the index](README.md) for why and for the rest.

- **A word is a Unicode word, and that is decided once for the whole editor.** MDEDIT-57 took
  `unicode-segmentation` (UAX #29) rather than an alphanumeric-run classifier, which splits `café` at
  a decomposed accent, takes a whole CJK run as one word, and cuts `don't` in half. Ctrl+arrows and
  MDEDIT-50's wrap-the-word want the same definition. One deviation, deliberate: UAX #29 breaks a run
  of punctuation into one segment per character, so runs of *non-word* segments are joined — word
  segments are not, because joining those is the CJK failure again. See `Document::word_at`.
- **Inline formatting removes delimiters it can point at, not ones it guessed.** MDEDIT-50:
  `Document::toggle_inline` uses the marker spans, so `**a _b_ c**` with the caret in `b` takes off
  the italic pair and nothing else. That is the differentiator — every editor that bolts Markdown
  buttons onto a text widget does un-bolding with a regular expression and gets nested emphasis
  wrong. Toggling twice is byte-identical, property-tested.

  **Ctrl+B is bold, and the file pane moved to Ctrl+Shift+E.** Non-negotiable: a Markdown editor
  where Ctrl+B moves a sidebar is wrong in a way people notice within a minute. Ctrl+I is italic,
  Ctrl+Shift+X strikethrough, Ctrl+E inline code — the last is this project's choice rather than the
  ticket's, and the weakest of the four.

  **Inside a code span the inline toggles do nothing.** `**` there is not markup, so a second press
  could not find it to take away, and a toggle that cannot be un-toggled is not one. The empty pair a
  press with no selection leaves behind *is* matched, textually and narrowly, for the same reason —
  otherwise pressing the chord twice by mistake leaves `****` with no way off but backspace.
- **Home and End move within the caret's visual row.** MDEDIT-192. Until then both plain keys
  went to the ends of the document, the same as Ctrl+Home and Ctrl+End, so two of the four bindings
  were one command twice. No test pressed any of them, and the code was duplicated between
  `handle_chord` and the plain key handler, which is how they stayed identical without anyone
  noticing.

  **The visual row, not the source line**, because Up and Down already move by visual row and a
  wrapped paragraph's continuations each have a start of their own. **Home and End are point
  gestures**: `press_home` and `press_end` aim beyond the left or right edge of the caret's row,
  at its vertical middle, through the same hit test a click uses. So End inherits MDEDIT-188's
  affinity for free. At a soft wrap the row's end is the same byte as the next row's start, and End
  leaves the caret drawn on the row it ended, which is exactly what a click past that row's end
  already did.

  **In preview Home stops after a concealed marker, and that is not a style choice.** A caret
  before `# ` or `- ` draws at the same x as the marker's far edge, and `past_concealed` is the
  invariant every motion keeps. **Plain markup conceals nothing, so Home reaches column zero
  there**. That asymmetry, Home asking the mode while the arrows did not, is what found
  MDEDIT-194, below. **No two-press smart Home**, which toggles
  between the text and the margin. It would be a second definition of a row's start, and nobody had
  asked for one.

  Ctrl+Home and Ctrl+End are `press_document_edge`, so a test can tell all four apart from one
  caret. What no test can reach is the line mapping a key to its method, because a winit `KeyEvent`
  cannot be built outside winit. That line is a check by hand, as Ctrl+Enter's is (MDEDIT-175). One
  hand-mutation survives as equivalent: Home's aim of `f32::MIN` behaves the same as `0.0`, because
  document coordinates start at the text's left edge even when the view is panned.
- **Plain markup conceals nothing, so the caret goes everywhere in it.** MDEDIT-194. In plain
  markup Left from byte 2 of `# Title` did nothing and Right from byte 0 jumped to 3, while a click
  could land between: the keyboard could not reach the markers that `Ctrl+/` exists to let you
  edit. `Document::concealed_at` answers by **language**, because plain markup is a way of drawing
  the parse rather than a different one, and every motion asked it regardless of mode.

  **Fixed in `Editor::concealed_at`, the one place every motion, Home, Backspace and Delete ask**,
  rather than in each caller as MDEDIT-192 first did for Home. In plain markup it answers `None`.
  The document stays mode-free, as the view mode is the editor's business. **Backspace and Delete
  take one byte of a marker there, and a link's other half stays.** Taking a marker whole, and its
  pair with it, is preview's answer to bytes nobody can see, and in plain markup they are seen.

  **Picture spans are dropped in plain markup too**, not left for the next frame to empty. They are
  what the last frame drew, and an arrow pressed straight after `Ctrl+/` would otherwise step over
  syntax that is now on screen. A test toggles and walks before another frame to hold that.

  **Leaving plain markup moves the caret out of a marker it is in.** Found in review: with the
  caret free to stand in `# `, Ctrl+/ back to preview left it at byte 1, drawn just before the `T`,
  and typing gave `#x Title` — a heading silently turned into a paragraph. A click in plain markup
  could already do this on `main`; this ticket made it the ordinary keyboard workflow.

  **Checked where the character arrives, not on each route in.** A second review found the toggle
  was one route of several: the mode is the editor's and the selection each tab's, so another tab
  keeps a plain-mode caret; undo restores the caret an edit was made from; and go-to-line, find and
  a restored session can all name a marker's first byte — which also meant opening a file that
  starts with a heading and typing wrote `word# Notes`, on `main`. So `Editor::insert`, which every
  key, IME commit, paste and Enter goes through, first puts both ends of the selection through
  `past_concealed` (`leave_concealed`). The toggle does too, so a selection is right before a
  Backspace. Neither touches a selection that is already outside, so a caret keeps its affinity.
- **Undo groups break on caret movement, not on a timer.** Deliberate — see `crates/document/src/history.rs`.
  It means a long pause mid-word still undoes as one step, which is the one place the behaviour
  differs from editors that use a clock.
- **Ctrl+Enter ticks the task on the caret's line.** MDEDIT-175. MDEDIT-142 made a box pressable,
  and in preview that left the mouse as the only way to tick one: the caret steps over the bullet
  and the box as one concealed run, so it cannot stand in `[ ]` to type the `x`. Obsidian's binding
  for the same thing. `Document::toggle_selected_tasks` writes the byte between the brackets, as a
  press on the box does, and puts the selection back, so the caret never moves.

  **A selection applies uniformly, as `set_block` does**: any unticked box means tick them all, and
  only when every one is ticked does a press untick them. Toggling each turns "three done, one not"
  into the reverse, and leaves no press that reliably finishes a list. A box already in the state
  asked for is not written, so `[X]` keeps its capital. One press is one undo step, however many
  boxes.

  **A line with no box is left alone.** Obsidian makes it a task; this does not, so the chord only
  ever changes a box's state and never what a line is. The Task button already makes a task. The
  boxes are the parse's, so `[ ]` in a code block is not ticked, and plain markup works the same,
  because concealment is how a box is drawn, not whether there is one.

  **No menu item.** Bold, italic and the heading levels have none either. The Formatting group of
  the shortcuts reference is where this is written down, and `tests/shortcuts.rs` holds the two
  together. **Ctrl+Shift+Enter is left unbound** on purpose: it is "insert a line above" in VS Code
  and Word, and a chord nobody has claimed is cheaper to keep free than to take back.

  `handle_chord` hands Enter on to `apply_chord` as `"\n"`, as it hands Tab on as `"\t"`, so a test
  can press it. That one mapping stays a manual check, because a test cannot construct the winit
  `KeyEvent` it reads.

## MDEDIT-244: a `\r\n` is one step, and the caret is never inside it

`hit.rs` ended a row before the `\n` only, so End in a CRLF file put the caret after the `\r` and
typing split the ending. Rows now end as `blocks::ends_line` says: before the `\r\n`, and at a lone
`\r`.

Left, Right, Backspace and Delete take the pair as one. **`Document` also moves a selection end out
of the pair**, in `set_selection` and after an edit, so a restored session, or a deletion that brings
a `\r` and a `\n` together, cannot leave the caret there. Both are needed: without the steps, Right
would be moved back to where it started.

A lone `\r` was still not a line to ropey's line count, `view::fence_of` or a table's row spans;
MDEDIT-249 changed that.

## MDEDIT-248: new text takes the ending around it, not the file's

The formatting and table commands wrote `\n` into CRLF files. `Document::ending_at` now picks the
ending: that of the line holding the edit, else the line before, else `\n`. There is no case for the
line after: a line with no ending is the last one.

**Neighbours, not a majority**, so an edit in a mixed file matches what is beside it, and
`mdedit-document` does not need the file's format from `mdedit-file`. Enter still writes the file's
own ending (MDEDIT-59).

**A table edit keeps each surviving row's ending**, the delimiter row's included. A new row takes the
ending of the row it was added beside. A table that ended without a line break still does.

A lone `\r` is a line's ending like the others, so new text in a CR file is written with it
(MDEDIT-249).

Removing a fence now finds the closing line from the block's last byte; the old arithmetic could land
on the line after the block and delete the next block's fence.

## MDEDIT-249: a lone `\r` ends a line everywhere

The parser ends a line at a lone `\r`, and the table model did not, so Insert Row and Delete Row on a
CR file panicked. The model now splits with `ending::lines_inclusive`, and a row or column the split
does not have refuses the command.

ropey's `cr_lines` feature is on, so the gutter, Go to Line and `source_line` count the same lines
(not `unicode_lines`: U+2028 and form feed stay ordinary characters). Measured on 10 MB, in release: building
the rope went from 5.7 ms to 7.6 ms, and 100,000 one-character edits from 74 ms to 92 ms.

Two parsers knew only `\n`. pulldown-cmark read a CR file's backtick fence as prose, so `markers` hands
it a copy with each lone `\r` written `\n`, byte for byte. syntect coloured a whole CR fence as one line,
and `highlight` does the same for it.
Both borrow the source unless it holds a lone `\r`. One `markers` parse of a 1 MB CRLF document with
125,000 lines, in release: 35-37 ms before MDEDIT-249, 45 ms when every source with a `\r` was copied
line by line, 37-38 ms borrowing.

**The formatting and table commands, Enter, typing and paste do not make one ending of two.** An `\r`
written or left in front of an `\n` is a `\r\n`, and a line disappears. `Document::fit_endings`
rewrites the endings being inserted. Where a command removing a line would bring the two together, the
`\r`s before it become `\n`: the one case where a surviving line's ending changes.

**Every plain deletion can still join them:** Backspace, Delete, Cut and a replacement with nothing,
Replace All included, turn `a\rfoo\nb` into `a\r\nb` when `foo` goes. None of them is changed here.

## MDEDIT-255: the caret is never inside a character

There were two faults. **The crash needed no misplaced caret:** with the caret between `*` and `é`,
Ctrl+I panicked, because `empty_pair` sliced one delimiter's length past the caret and into the
`é`. Separately, commands that work a caret out by arithmetic could leave it inside a character,
where typing was refused. **`set_selection` moves each end back to the start of its character and inside the buffer**,
so no command has to be right about that. It does not make the caret the one a user would expect:
removing a fence works its own out, and block and table commands still approximate.

Snapping cannot cover an offset that is not a caret. `empty_pair` adds a delimiter's length to one,
so it reads with `str::get`.

## MDEDIT-254: a table in a quote or list item keeps each line's prefix

The table's block starts after the first line's prefix, and every later line still has its own. Those
were read as part of the first cell and dropped on the way out, so a row insert could nest the quote
deeper or move rows out of a list item. Each line's prefix is now on the model, as written, and goes
back byte for byte. A new row takes the prefix of the line above it, never the header's, which may
hold a list marker. The indent of an ordinary table is kept the same way.

**A table the split reads differently from the parser is not rewritten.** The parser takes `\\|` for
an escaped pipe and the split does not. A row missing its quote marker needs no such check: the
parser ends the table there.

**Delete Table in a container is chosen by its result, not by the shape of its marker.** Three rounds
of review found marker shapes a hand-written test of them missed: task boxes, indents, tabs, and
markers stacked on one line. `removal.rs` now tries, in order, removing the table alone (an empty
line of the container stays), removing the blank lines after it too (an item may open with only one),
and removing it with its line's markers, innermost first (an empty item cannot interrupt a paragraph,
and three `-` alone are a thematic break). Each is parsed, and the first that leaves every other block
with the same kind, text and containers is made. Only a quote or item that held nothing but the table
may go. Where none passes, nothing is changed. A table in no container is checked only where its
going could matter (MDEDIT-262, below).

The price is one parse per candidate tried, on top of the one the edit always cost. Delete time in
milliseconds with the table in a list at the end of the file, against the same edit unchecked. The
first candidate is taken, or three are refused. Measured on an i7-1270P on mains power with no other
build or test running, release build, one run each:

| 5 MB of | Unchecked | First candidate | Refusal |
| --- | --- | --- | --- |
| Short paragraphs | 94 | 202 | 346 |
| Mixed content | 175 | 400 | 588 |
| One-line list items | 236 | 549 | 825 |
| Quotes | 341 | 848 | 1159 |
| Definitions | 316 | 839 | 1233 |
| Lines of eight nested items | 612 | 1431 | 2093 |

At 1 MB each is about a fifth of that. Most of it is parsing. Only the four innermost markers of a line
are tried, which bounds the count at six.

## MDEDIT-261: a body row past the header's cell count is not a column

GFM ignores the cells of a body row past the header's count. `Table::columns` took the widest row, so
any row or column command wrote those ignored cells out as a real column. It is now the header's
count. Extra cells stay in their row after the last column, trimmed and unpadded, and count towards no
column's width, so no text is lost and the parser reads the same cells as before. A new row takes the
header's count. Deleting a column drops that cell from each row that has it. The last-column
refusal counts the header's cells. A table whose header the split reads with fewer cells than the
parser (a U+00A0 or U+3000 the split trims) is not edited at all.

## MDEDIT-262: a table that ends the block above it

A table in no container also ends the list, footnote or definition above it, so with its lines gone
indented text after it joined that block. The same check is now made, but only where the first line
with content after the table starts with a space, a tab or `:`, or is a `[` line holding `]:`, or the table has no blank line
on either side (a `---`, an empty item or a list numbered from 2 cannot interrupt the paragraph it
then meets). A `:` makes a term of the paragraph above, and the parser looks past a reference
definition, which is no block, to find one. Blank means spaces and tabs only, as the parser has it.
Any other delete costs no extra parse.

The lines go whole if that passes, else the table's text alone, leaving an empty line, else nothing
changes. No number of blank lines ends a list in front of text indented far enough for it, so there
is no edit to try for the ticket's own case. Two lists becoming neighbours is allowed, and so is two
runs of indented code becoming one, where the first block of the result does reach over the second.
Every quote and item that survives has to keep its parent, an empty one too. One known limit: a line
holding only `>` inside an item's unclosed fence is not noticed when it moves, before this or after.

Delete time in milliseconds with the table at the end of the file, release build, one run each on a
Windows PC also running other work, so rough. Unindented text after the table costs what it did
before the check (1 MB: 144, 362 and 441 against 121, 393 and 332 with it).

| After the table | 1 MB paragraphs | 1 MB mixed | 1 MB list items | 5 MB paragraphs | 5 MB mixed | 5 MB list items |
| --- | --- | --- | --- | --- | --- | --- |
| Unindented | 121 | 393 | 332 | 664 | 1890 | 1911 |
| Indented, deleted | 332 | 731 | 980 | 1951 | 4043 | 4896 |
| Indented, refused | 385 | 904 | 1434 | 1960 | 4113 | 5609 |

A delete with no blank line on either side is checked too, and costs about twice a plain one: 580
against 279 ms at 1 MB and 2.6 against 1.1 s at 5 MB, as measured in review.

The parser keeps a paragraph that follows a definition list inside that list, table or no table. An
unchecked delete lets that happen; a checked one counts the list as a container and refuses, so text
indented one space after a table after a definition list keeps the table.

**Two tables can share a byte** (MDEDIT-263). When the end of one table is the start of the next,
the byte belongs to the table that starts there: `table_at` and `caret_cell` both take it from one
helper, so a command never reaches the table above the caret. A caret at the end of a table with no
table after it still takes that table, which is what keeps a lone table editable at the end of a file.
