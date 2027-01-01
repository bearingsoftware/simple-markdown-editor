# simple-markdown-editor

A native WYSIWYG Markdown editor in Rust. Windows first, portable later.

Not an Electron app, not a webview. The buffer holds literal Markdown and syntax is *concealed*
rather than converted, so opening a file and saving it returns the same bytes.

## State

A working editor on Windows. It opens, edits and saves files without changing any byte nobody
touched. It has a window, a renderer, menus, tabs, a file pane, a scrollbar, a status bar, undo,
inline formatting, crash recovery and a settings file. It finds, replaces and goes to a line.

It does not run off Windows. There is no portable text-layout backend yet, and that is the first
known gap. [`AGENTS.md`](AGENTS.md) has the stack and the decisions behind it, and
[`docs/decisions/`](docs/decisions) has the detail for each area.

| Crate | What it does |
|---|---|
| [`mdedit-offsets`](crates/offsets) | Distinct types for the coordinate spaces the editor carries at once |
| [`mdedit-language`](crates/language) | What the editor needs from a language: spans with a role, block extents, and what is wrong with the syntax |
| [`mdedit-markers`](crates/markers) | Partitions Markdown source into syntax-marker and content spans |
| [`mdedit-json`](crates/json) | Error-tolerant JSON lexer that produces spans, plus a separate strict check |
| [`mdedit-yaml`](crates/yaml) | The same for YAML, hand-written |
| [`mdedit-xml`](crates/xml) | The same for XML |
| [`mdedit-toml`](crates/toml) | The same for TOML |
| [`mdedit-ini`](crates/ini) | The same for INI and `.cfg` files |
| [`mdedit-highlight`](crates/highlight) | Highlighting for fenced code, chosen by the info string |
| [`mdedit-image`](crates/image) | The trust boundary for an image's path, and a PNG decoder behind size caps |
| [`mdedit-document`](crates/document) | Rope buffer that keeps that partition current across edits, plus selection, which markers are concealed, the heading trail, undo and inline formatting toggles |
| [`mdedit-text`](crates/text) | The text-layout trait — what the editor asks for, independent of who shapes it |
| [`mdedit-text-dwrite`](crates/text-dwrite) | DirectWrite implementation of that trait. Windows only |
| [`mdedit-menu-win`](crates/menu-win) | The native menu bar. Windows only |
| [`mdedit-shell-win`](crates/shell-win) | The Explorer verb that opens files in one process, and its COM server. Windows only |
| [`mdedit-file`](crates/file) | Reads and writes files without changing a byte that was not edited |
| [`mdedit-session`](crates/session) | Tabs as lightweight handles, the session file that restores them, and crash recovery |
| [`mdedit-app`](crates/app) | The window: winit + wgpu, the glyph atlas, the layout cache, chrome, the find bar and settings. Builds the `mdedit` binary |

```bash
cargo run -p mdedit-app --release -- FILE.md   # the editor, Windows only
cargo test                                     # the test suite, doctests included
cargo clippy --all-targets --all-features -- -D warnings
cargo deny check
cargo bench -p mdedit-markers
```

## Keystroke latency

Measured on this machine over 400 keystrokes into the sample document, reported as percentiles
rather than a mean, and taken under power-save as well as plugged in — `docs/research/06` is
explicit that a mean on AC is the least informative number available.

| | p50 | p90 | p99 | max |
|---|---|---|---|---|
| Balanced, AC | 1.91 ms | 2.36 ms | 2.73 ms | 6.17 ms |
| Power saver | 2.28 ms | 2.77 ms | 3.55 ms | 9.20 ms |

Budget is p50 <= 3 ms and p99 <= 8.3 ms. This measures keystroke to `present()` returning, which
excludes the input stack before winit sees the key and the compositor after — so it is a lower
bound on true keystroke-to-photon, not the whole path.

## The invariant everything rests on

Concatenating the segments reproduces the source **byte for byte** — proven over all 652 CommonMark
0.31.2 spec examples, and again after arbitrary sequences of insert, delete and replace.

That is what makes decorate-the-source safe: a renderer can conceal every marker span and still be
holding the user's exact bytes. If it ever fails, the architecture is wrong, and the tests are
positioned to say so as soon as a renderer draws from them.

## Working on this

Read in order:

1. [`AGENTS.md`](AGENTS.md) — the project guide. Baseline standards, project rules, what blocks review.
2. [`CONTRIBUTING.md`](CONTRIBUTING.md) — set-up, the checks CI runs, and how to send a change.
3. [`docs/research/`](docs/research) — seven briefs behind the major decisions. Start with the
   [README](docs/research/README.md); the decisions are evidenced, so don't relitigate them without
   new evidence.

Work is tracked in Jira `MDEDIT`, with plans and findings in the Confluence space of the same key.
That tracker is private, so `MDEDIT-*` references in commits and docs will not resolve for outside readers.

## Not portable yet

Apart from the three Windows-only crates and the app, the crates are headless and platform-agnostic,
and CI runs their tests on Linux. The app does not run there, because there is no portable text
backend yet.

**The font-fallback probe** ([`spikes/font-fallback`](spikes/font-fallback)) — confirmed that
`fontique` resolves `script = Hani` to a single fallback family and stops, so Simplified-Chinese-only
characters render as tofu even with SimSun installed
([parley#644](https://github.com/linebender/parley/issues/644)).
[parley#689](https://github.com/linebender/parley/pull/689) fixes it and has been verified against
this probe, but is unmerged and unreleased. Until it ships, **the text layer is DirectWrite-first** —
see `AGENTS.md`.

Neither this probe nor the DirectWrite backend can be exercised from WSL: `fontique` uses DirectWrite
on Windows and fontconfig on Linux, so a WSL run tests the code path that is not broken.

**IME** on Windows is still unverified. Injected input never opens an IME, so the check needs a person
at a Windows keyboard with an IME installed. It is tracked as MDEDIT-6, and CI does not run it.

## Versions and releases

Versions follow [SemVer](https://semver.org) and tags look like `v0.1.0`. Commits use conventional
prefixes (`feat`, `fix`, ...); `release-please` reads them, keeps a release PR open with the next
version and changelog, and merging that PR tags the release and creates a draft, which is
published once its files are attached.

## Code signing policy

Windows binaries are not signed yet, so SmartScreen warns on first run. [Code signing policy](docs/code-signing-policy.md)

## Privacy

The editor sends nothing over the internet. It stores a list of your open and recent files, your
settings, a log and any unsaved text on your own PC. [Privacy policy](https://bearingsoftware.com/products/simple-markdown-editor/privacy)

## Licence

MIT.
