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

A new dependency between crates fails `tests/layers.rs` until it is listed there with a reason in the
PR; editor workflows live in `crates/app/tests/features/`
([`docs/build-and-test.md`](docs/build-and-test.md#scenarios-mdedit-235)).

CI also runs the MSRV check, `cargo +1.92.0 check --all-features`, on Linux and Windows. The `+1.92.0`
is needed: a bare `cargo` obeys the toolchain pin.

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

release-please keeps a release pull request open with the next version and changelog. Merging it
tags the release and creates a draft. The draft is published once its files are attached. The full
process, and what to do when a run fails part way, is in
[the Releases section of `docs/build-and-test.md`](docs/build-and-test.md#releases-mdedit-140-mdedit-137).
