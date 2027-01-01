# Code signing policy

Status: Windows downloads are not signed yet, so Windows shows an unknown publisher. Check a
download against `SHA256SUMS.txt` on its release page before running it.

## Team

Committer, reviewer and approver are all [chattersley](https://github.com/chattersley).

## How releases are built

GitHub Actions builds every release from the tagged commit, following
[`package.yml`](../.github/workflows/package.yml). Nothing is built on a developer's machine.

## Privacy

This program will not transfer any information to other networked systems unless specifically
requested by the user or the person installing or operating it.

The [privacy policy](https://bearingsoftware.com/products/simple-markdown-editor/privacy) says what the editor stores on your PC.
