# Contributing

Read [`AGENTS.md`](AGENTS.md) first. It has the project rules, and the one that outranks the rest is
byte preservation: opening a file and saving it must produce the same bytes.

## Set-up

**Windows** is where the editor runs, so it is where a change to the app is checked by hand.

1. Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` pins the channel, and rustup
   installs it the first time you run `cargo` in the repository.
2. Install the Visual Studio Build Tools with the "Desktop development with C++" workload, for the MSVC
   linker.
3. Install the test runner: `cargo install cargo-nextest --locked`.
4. Install the dependency checker: `cargo install cargo-deny --locked`.

**Linux** runs the headless crates. You can run the tests, the doc tests, clippy and the scans there,
and CI runs the same on Linux. The app does not run on Linux, and neither does the DirectWrite backend.

## Run the editor

```bash
cargo run -p mdedit-app --release -- FILE.md
```

The binary is `mdedit`. Rendering and hit-testing are checked by hand on Windows, because CI cannot
open a window. [`docs/build-and-test.md`](docs/build-and-test.md) says what CI can and cannot see.

## Checks CI runs

Run these before you push. Each one is a CI gate.

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo nextest run --all-features
cargo test --all-features --doc
cargo doc --no-deps --all-features
cargo deny check
```

A new dependency in any crate fails `tests/layers.rs` until it is listed there with a reason in the
PR; editor workflows live in `crates/app/tests/features/`
([`docs/build-and-test.md`](docs/build-and-test.md#scenarios-mdedit-235)).

CI also runs the MSRV check, `cargo +1.92.0 check --all-features`, on Linux and Windows. The `+1.92.0`
is needed: a bare `cargo` obeys the toolchain pin.

## VS Code extension

The extension is in [`extensions/vscode`](extensions/vscode), and its tests run on any platform. You
need [Node.js](https://nodejs.org); CI uses version 26, on Linux. A change under that folder runs these checks in CI,
so run them before you push:

```bash
cd extensions/vscode
npm ci
npm run check
npm test
npx vsce package
```

`npx vsce package` writes a `.vsix` file, which git ignores. To try it, run "Extensions: Install from
VSIX..." from the Command Palette in VS Code. The extension itself only works on Windows, with the editor
installed.

## Scans

The security workflow runs gitleaks over the history and osv-scanner over every tracked lockfile. Both
scans run on Linux only, and need Python 3.11 or newer, git and curl. To run them locally, use a fresh
runner temporary directory:

```bash
RUNNER_TEMP="$(mktemp -d)" bash .github/actions/gitleaks/scan.sh
RUNNER_TEMP="$(mktemp -d)" bash .github/actions/osv-scanner/scan.sh
```

A real secret is revoked before anything else. A false positive goes in `.gitleaksignore` by
fingerprint, and an osv-scanner ignore needs a reason and an end date. See
[`docs/build-and-test.md`](docs/build-and-test.md#scans-mdedit-233).

## Coverage

The `coverage` job in CI fails a pull request whose coverage is under a floor in
[`scripts/coverage-floors.json`](scripts/coverage-floors.json). Do not lower a floor to make a
change pass. Raising one is a separate commit. The details are in
[`docs/build-and-test.md`](docs/build-and-test.md#coverage).

## Commits

Use Conventional Commits with the ticket key as the scope, for example
`feat(MDEDIT-12): add marker locator`. The tracker is private, so outside contributors should use a
plain scope, such as `fix(deps)` or `docs`, and describe the change in the body.

## Branches and pull requests

Branch from `main`. Keep a pull request to one change, and make each commit say what it does. Earlier
commits stay in the history, including an approach that was dropped.

Merge with a merge commit, never a squash, because the sequence of commits is part of the record.
Give the merge an empty body, with `gh pr merge --merge --body ""`. GitHub writes the pull request
title into the merge commit's body, and release-please would read it as a second commit, so each
change would appear twice in the changelog.

## Releases

Only a maintainer can release. release-please keeps a release pull request open with the next version and
changelog, taken from the commit prefixes.

1. Check that CI passed on the release pull request and that its changelog reads correctly.
2. Merge it with an empty body, using its number for `N`: `gh pr merge N --merge --body ""`.
3. Watch the Release Please run on `main`. It tags the release, creates a draft, builds the files, attaches
   them and publishes the draft last.
4. Check the release is published, not a draft, and has three files: the portable zip, the installer and
   `SHA256SUMS.txt`.

If the run fails before the release is published, never use **Re-run all jobs**. Follow Recovery in
[the Releases section of `docs/build-and-test.md`](docs/build-and-test.md#releases-mdedit-140-mdedit-137).
The `winget` job runs after publishing, so if only that one fails, the release is still good.
