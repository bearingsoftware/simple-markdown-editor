# 09 — Driving a window in CI

MDEDIT-236, measured 2026-12-30. **The answer is yes, with limits.** A hosted `windows-latest`
runner installed the editor, opened a file in a real window, took `SendInput` keystrokes, saved on
Ctrl+S with the expected bytes, closed with exit code 0 and uninstalled, 20 times out of 20.

**All 20 runs are marked failed**, and the pass rule that marked them was left as it is. One step,
typing `é`, failed every time. The keystroke was sent as `VK_PACKET`; winit delivers the character
in `KeyEvent.text`, and the editor reads only `logical_key`, so it is dropped. That is a defect in the
editor, not a limit of the runner: the same window took the ASCII keys and the Ctrl+S around it in
every run. The trial found it on its first measured run.

The limits: the runner's account is elevated, nothing here used a mouse, an input method or a menu,
and the window does not fit the desktop.

[Run 52851791091](https://github.com/bearingsoftware/simple-markdown-editor/actions/runs/52851791091),
commit `9750937`: one job builds the release exe and the installer, 20 jobs each drive it on a fresh
runner. The workflow is `.github/workflows/window-trial.yml` and the driver
`spikes/window-ci/drive.ps1`, on the branch `spike/mdedit-236-window`.

## What was measured

| | all 20 runs |
| --- | --- |
| runner image | `win25-vs2026` 20261213.340.1, Windows 10.0.26100 |
| session | 2, interactive, window station `WinSta0`, input desktop `Default` |
| desktop | 1024x768 |
| display controller | Microsoft Hyper-V Video |
| foreground | `SetForegroundWindow` succeeded and `GetForegroundWindow` agreed |
| elevation | driver and editor both elevated |
| input route | `SendInput`; the posted-message fallback never ran |
| errors in the app's log | none |

The display controller is what Windows reports. **The adapter wgpu chose was not recorded.**
MDEDIT-123 found that hosted runners offer only the software Basic Render Driver on DX12
([07](07-rendering-in-ci.md)), which is probably what drew these windows.

### Time per step

From the 20 result files, in milliseconds.

| step | passed | p50 | max |
| --- | --- | --- | --- |
| silent per-user install | 20 | 2830 | 4777 |
| per-user mode and registry check | 20 | 50 | 69 |
| start the process | 20 | 11 | 15 |
| window visible with the expected title | 20 | 386 | 919 |
| bring to the front | 20 | 9 | 12 |
| text drawn, then two captures and a colour count | 20 | 1350 | 3436 |
| type `Run 42 ` until the title shows modified | 20 | 82 | 139 |
| Ctrl+S until the bytes match | 20 | 15 | 673 |
| type `é`, save, wait for the bytes | **0** | 15051 | 15085 |
| capture after typing | 20 | 350 | 455 |
| close, exit code 0 | 20 | 105 | 289 |
| silent uninstall | 20 | 1043 | 1549 |

The `é` figures are the driver's 15 s timeout. The other steps add up to 6.5 s a run at the median
and 10.9 s at most. Capture time is mostly the driver counting pixels one at a time, so it says
nothing about how fast the editor draws.

### Job time and queue time

| | |
| --- | --- |
| whole run, created to finished | 5 min 49 s |
| build job (no cargo cache) | 275 s, of which `cargo build` 188 s |
| drive job | p50 40.5 s, 36 to 46 s; 818 s for all 20 |
| queued before starting | 2 to 3 s for the build and each drive job, 7 s for the summary |

All 20 drive jobs ran at once. The queue times are one afternoon's and are not a promise.

### What the screenshots show

The editor opens 900x700, which with its title bar and menu **does not fit a 1024x768 desktop**. In
the screen captures the taskbar covers the bottom of the window, the status bar with it. The text
under test is at the top and is visibly drawn, including the CJK characters and both emphasis styles.

This also weakens the driver's own check. It passes on more than 16 distinct colours on screen, and
the taskbar is on screen: the check alone does not prove the editor drew anything. `PrintWindow` does:
it captures the window by itself, found 750 colours and produced a byte-identical image in all 20
runs, status bar included. A test built on this should assert on `PrintWindow`, and should size the
window to fit before it clicks anywhere.

### Runs 11 and 16

In the `é` step, 18 runs report "file not changed while waiting" and runs 11 and 16 report "file
changed", although all 20 ended with the same 163 bytes, those of the earlier save.

The driver sends Ctrl+S, then reads the file once to have something to compare with, and returns
nothing for that read if the file is in use. The editor saves even when the text has not changed, by
writing a temporary file and renaming it over the document. A first read that collided with that
rename would be empty, and the unchanged file read 15 s later would then count as "changed". **That
is the likely explanation and it is not proven**: the driver did not record the first read. A partly
written document is not a candidate, because the rename replaces the file whole. The message is a
fault in the driver's diagnostics; it did not affect any result.

## What 20 runs can and cannot show

No step other than `é` failed in 20 tries. If runs were independent, that puts the per-run failure
rate **below about 14%, at 95% confidence**, and no lower: 20 clean runs are what a 5% flake produces
more than one time in three. Showing a rate under 1% takes about 300 clean runs.

They are also not independent. All 20 ran within one minute, on one image version. They say nothing
about an image update, a busy day, or a step that depends on the time, such as a notification taking
the foreground.

## What this means for MDEDIT-237

**Test this way**, because it was measured here: install and uninstall, launch with a file, the
window and its title, keyboard input and chords, the saved bytes, a normal close and its exit code,
and "something was drawn" through `PrintWindow`.

**Possible but not measured:** mouse clicks and hit-testing, native menus, dialogs, and opening
several files from Explorer. Each needs its own trial before it is relied on.

**Still needs a person:**

- A non-elevated user. The runner's account is elevated, so the editor ran elevated. The installer
  ran in per-user mode and wrote only per-user registry entries, but "no UAC prompt" and drag and
  drop from Explorer were not exercised.
- Real GPUs, other display scales and more than one monitor. One 1024x768 software-drawn desktop is
  all there was.
- Input methods, dead keys and non-US layouts.
- Whether the picture looks right, and how fast it feels.

**Cost per pull request**, for one drive job and not twenty: a release build and installer (about
4 min 35 s uncached) then about 40 s of driving, so a little over 5 minutes before the result, beside
the existing jobs rather than after them. About 15 s of the 40 is the `é` timeout. Hosted runners are
free for a public repository, so the cost is waiting time.

Start it as a check that does not block merging, and count its failures over some weeks before it
does. Do not retry a failed step: a retry would hide the rate the check is there to measure.

## Second run

> **Not run yet.** To be filled in after the trial is repeated on a build that fixes the dropped `é`:
> the run link and commit, how many of 20 passed, every failing step, and any change to the times
> above.

## Re-running it

Push to `spike/mdedit-236-window`. The summary job prints the table, and each drive job uploads its
`result.json`, screenshots and logs for seven days. Do not run `drive.ps1` on a machine somebody is
using: it types into the desktop and replaces the installed editor, and it refuses to start outside
GitHub Actions.
