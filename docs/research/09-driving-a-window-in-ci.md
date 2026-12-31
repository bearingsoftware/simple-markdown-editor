# 09 — Driving a window in CI

MDEDIT-236, measured 2026-12-30 and 31. **The answer is yes, with limits.** A hosted `windows-latest`
runner installed the editor, opened a file in a real window, took `SendInput` keystrokes, saved on
Ctrl+S with the expected bytes, closed with exit code 0 and uninstalled. In the second and third runs
every required step passed in all 20 jobs. Only those two runs show that text reached the screen when
the file opened: the first run's check of that was passed by the taskbar.

**In the first run all 20 jobs failed**, on one step: typing `é`. The keystroke was sent as
`VK_PACKET`; winit delivers the character in `KeyEvent.text`, and the editor read only `logical_key`,
so it was dropped. That was a defect in the editor, not a limit of the runner, and the trial found it
on its first measured run. MDEDIT-245 fixes it.

**An emoji sent as Unicode input is still lost**, in 40 of 40. It is logged as its own bug, and was
measured by a probe that does not count in pass or fail.

The limits: the runner's account is elevated, nothing here used a mouse, an input method or a menu,
and all 60 jobs ran on one image version.

## The three runs

| | first | second | third |
| --- | --- | --- | --- |
| run | [52851791091](https://github.com/bearingsoftware/simple-markdown-editor/actions/runs/52851791091) | [52868658676](https://github.com/bearingsoftware/simple-markdown-editor/actions/runs/52868658676) | [52943407591](https://github.com/bearingsoftware/simple-markdown-editor/actions/runs/52943407591) |
| commit | `9750937` | `578a8ef` | `95ac2a0` |
| editor | without the fix | with the `é` and line break fix | and with the tab fix |
| started (UTC) | 12-30 22:19 | 12-31 00:14 | 12-31 09:54 |
| jobs passed | 0 of 20 | 20 of 20 | 20 of 20 |
| failing step | `é`, 20 of 20 | none | none |

In each, one job builds the release exe and installer, and 20 jobs each drive it on a fresh runner.
The workflow is `.github/workflows/window-trial.yml`, the driver `spikes/window-ci/drive.ps1`.

**The second run did not cover tabs.** The third added a step for one.

## The runner

The same in all 60 result files, except where noted.

| | |
| --- | --- |
| image | `win25-vs2026` 20261213.340.1, Windows 10.0.26100 |
| session | 2, interactive, window station `WinSta0`, input desktop `Default` |
| desktop | 1024x768; 96 DPI (recorded in runs two and three) |
| display controller | Microsoft Hyper-V Video |
| adapter | WARP (runs two and three) |
| foreground | `SetForegroundWindow` succeeded and `GetForegroundWindow` agreed |
| elevation | driver and editor both elevated |
| input route | `SendInput`; the posted-message fallback never ran |
| errors in the app's log | none |

The editor does not report which adapter wgpu chose. "WARP" rests on its process having loaded
`d3d10warp.dll` and no GPU vendor's driver, which agrees with MDEDIT-123
([07](07-rendering-in-ci.md)).

## What changed in the driver

The first driver had two weaknesses.

- **Its "drawn" check did not show that the editor had drawn.** The editor opens 900x700, which did not
  fit the desktop: the taskbar covered the status bar and was inside the screen capture. The check
  passed on more than 16 colours anywhere in that capture. In 19 of the 20 jobs the capture held no
  editor at all above the taskbar, only white and black (2 colours in the document area, rows 78 to
  460); job 10 alone showed the text. So all 20 "drawn" passes of the first run are void as evidence.
  `PrintWindow`, taken just after, had the text in 20 of 20 (342 colours in the document area), and so
  did the screen capture taken after typing. Later runs fit the window to the work area (client
  1008x661) and count colours in the document area only, above 32, both on screen and through
  `PrintWindow`, polling until both pass. All 40 found 342 both ways, with the two images
  byte-identical.
- **It did not record what it read**, which left the note below unexplained. It now records every read,
  takes its comparison read before sending input, and shares delete access so that a read cannot block
  the editor's rename.

The later driver also requires `x`, CR, `y` as Unicode input to arrive with the file's CRLF, and from
the third run `p`, TAB, `q` with its tab. The emoji probe sends the two surrogates, then a real `z` so
that a save containing it proves they were handled. Nothing was inserted in any job.

**After the third run**, the capture taken after typing (`drawn-after`) was made to fail at or below
the same 32 colours; until then it only reported a number. No run has executed that assertion. The
recorded figures, 346 in all of run two and 347 in all of run three, would have passed it.

## Time per step

p50 / max in milliseconds, from the result files.

| step | first | second | third |
| --- | --- | --- | --- |
| silent per-user install | 2830 / 4777 | 2890 / 4435 | 2757 / 3212 |
| per-user mode and registry check | 50 / 69 | 50 / 65 | 53 / 60 |
| start the process | 11 / 15 | 12 / 14 | 12 / 15 |
| window with the expected title | 386 / 919 | 396 / 706 | 387 / 456 |
| bring to the front | 9 / 12 | 9 / 12 | 10 / 13 |
| drawn: captures and colour count (first run: proves nothing on screen) | 1350 / 3436 | 1778 / 2285 | 1753 / 2165 |
| type `Run 42 ` | 82 / 139 | 80 / 95 | 77 / 94 |
| Ctrl+S until the bytes match | 15 / 673 | 35 / 646 | 34 / 43 |
| `é`, save | failed at 15 s | 4 / 626 | 4 / 75 |
| `x`, CR, `y`, save | | 548 / 640 | 514 / 657 |
| `p`, TAB, `q`, save | | | 578 / 768 |
| capture after typing | 350 / 455 | 374 / 650 | 400 / 710 |
| close, exit code 0 | 105 / 289 | 320 / 498 | 289 / 525 |
| silent uninstall | 1043 / 1549 | 1068 / 1210 | 1074 / 1176 |

In the third run the required steps add up to 7.7 s a job at the median and 8.5 s at most; the probe
adds 1.2 s. Capture time is mostly the driver counting pixels, so none of this says how fast the editor
draws. The Unicode steps take about half a second to reach the file; the cause was not looked into.

## Job time and queue time

| | first | second | third |
| --- | --- | --- | --- |
| whole run | 5 min 49 s | 5 min 22 s | 5 min 53 s |
| build job, no cargo cache (`cargo build`) | 275 s (188) | 254 s (178) | 276 s (176) |
| drive job, p50 (range) | 40.5 s (36–46) | 27 s (23–41) | 25.5 s (23–55) |
| queued, build and drive jobs | 2–3 s | 2–6 s | 2–5 s |

All 20 drive jobs ran at once. Queue times from three runs are not a promise.

## The "file changed" note

In the first run's `é` step, jobs 11 and 16 reported "file changed" and the other 18 "file not changed",
although all 20 ended with the same bytes, those of the earlier save.

That driver sent Ctrl+S and then read the file once for comparison, getting nothing if the file was in
use. The editor saves even unchanged text, by writing a temporary file and renaming it over the
document, so a read that collided with the rename would be empty and the later read would differ.

**The read records do not settle this.** None of the reads in the second and third runs found the file
locked or missing. They do show a save is often complete by the first read (30 of 40 in the `é` step),
so a read made just after Ctrl+S can fall on the rename. The explanation stays likely and unproven. It
affected no result.

## What 60 jobs can and cannot show

If jobs were independent, no failure in n puts the per-job failure rate below these, at 95% confidence:

| steps | clean jobs | rate below |
| --- | --- | --- |
| install, launch, window, front, type, save, close, uninstall | 60 | 4.9% |
| text drawn on screen, `é` with the fix, line break | 40 | 7.2% |
| tab | 20 | 13.9% |

A 5% flake still produces 60 clean jobs about one time in 22. Showing a rate under 1% takes about 300.

The 60 are not one sample: the editor and the driver changed between runs. Nor are they independent:
they ran in three bursts within twelve hours on one image version. They say nothing about an image
update, a busy day, or an event that depends on the time, such as a notification taking the foreground.

## What this means for MDEDIT-237

**Test this way**, because it was measured: install and uninstall, launch with a file, the window and
its title, keyboard input and chords, Unicode input within the Basic Multilingual Plane, the saved
bytes, a normal close and its exit code, and "something was drawn" through `PrintWindow`, which captures
the window alone. Fit the window to the work area before clicking anywhere.

**A screen capture can be blank at first while `PrintWindow` is not**, as in the first run. So
`PrintWindow` shows that the editor rendered a frame, not that anybody could see it. A test that means
"it is on the screen" has to capture the screen, poll until the document area passes, and fail on a
timeout; one capture taken as soon as the window appears can fail a working build, and a check that
counts anything outside the document area can pass a blank one.

**Possible but not measured:** the mouse and hit-testing, menus, dialogs, and opening several files from
Explorer. Each needs its own trial before it is relied on.

**Still needs a person:**

- A non-elevated user. The installer ran in per-user mode and wrote only per-user registry entries, but
  "no UAC prompt" and drag and drop from Explorer were not exercised.
- Real GPUs, other display scales and more than one monitor.
- Input methods, dead keys and non-US layouts.
- Whether the picture looks right, and how fast it feels.

**Cost per pull request**, for one drive job: a release build and installer (four to five minutes
uncached) then about 30 s of driving, beside the existing jobs. Hosted runners are free for a public
repository, so the cost is waiting time.

Start it as a check that does not block merging, and count its failures for some weeks before it does.
Do not retry a failed step: a retry would hide the rate the check is there to measure.

## Re-running it

Start the "Window trial" workflow by hand (`gh workflow run window-trial.yml --ref <branch>`); it has
no other trigger. The summary job prints the tables, and each drive job uploads its `result.json`,
screenshots and logs for seven days. Do not run `drive.ps1` on a machine somebody is using: it types
into the desktop and replaces the installed editor, and it refuses to start outside GitHub Actions.
