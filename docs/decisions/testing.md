# Testing

## MDEDIT-235: cucumber is a dev-dependency only

Whole workflows are Gherkin scenarios, run by cucumber. It is a dev-dependency of `mdedit-app` with
only the `macros` feature, and nothing outside `tests/` may use it. Cucumber is async and the editor
core is not, so the tests drive it with `pollster`, which the app already depends on, and no runtime
is added. It runs inside the one integration binary (MDEDIT-182): a second binary would be a second
link of the editor.

Cucumber succeeds on an undefined step and on a file with nothing in it, so the runner counts both as
failures.

## MDEDIT-235: the layer check is a test

Cargo rejects a cycle and accepts every other edge. The check is a test rather than a script or a CI
job because it then runs wherever the tests run, needs no tool to install, and its comparison can be
tested on made-up graphs. The list is exact both ways, so it cannot go stale by allowing what is no
longer there.

## MDEDIT-237: the end-to-end check asks from outside, and does not retry

The tests know the editor only by what a person or Windows can see: its window title, the bytes on
disk, its state folder, its log and the registry. Nothing was added to the editor for them. They use
what `docs/research/09-driving-a-window-in-ci.md` measured; what they need beyond that fails loudly
rather than falling back to a weaker check. No branch rule requires the workflow until its failure
rate has been counted, which is also why no step is retried and why runs on `main` are not cancelled.
