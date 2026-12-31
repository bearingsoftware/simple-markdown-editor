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
