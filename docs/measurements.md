# Measurements

How the Rust overlay compares with the Electron version it replaces, and
why the release build uses `opt-level = "s"`. Measured on 15 December 2026.

## Method

Both apps ran in the same headless GNOME Shell 50 session on Ubuntu 26.04
(`tests/gnome`), on a laptop with an AMD Ryzen 7 PRO 6850U. The session has no
GPU, so both draw with Mesa's software renderer; on a real desktop the
memory figures will differ, but the comparison holds.

- **Start:** from launching the process to GNOME showing its window, over
  5 runs.
- **Idle memory:** 30 s after the window shows, summed over every process
  the app started. PSS counts shared libraries once, split between the
  processes that use them, which is fair to an app made of several
  processes; RSS is given too.
- **Command to request:** from running `presenter-assist explain` to the
  request reaching a local stand-in for the model API, over 5 runs. It
  includes the 200 ms the card steps aside before a capture, the capture
  through the screen-sharing portal, and JPEG encoding. Model time doesn't
  count.

For the Rust overlay, run it yourself with:

```sh
scripts/cargo.sh build --release --locked
PA_CHECK=measure.py tests/gnome/run.sh stock
```

The Electron numbers came from the same script with `PA_MEASURE_CMD` set to
Electron's binary and the app folder (`electron --no-sandbox <app>`), in the
session image plus the libraries Electron links against (`libgtk-3-0t64`,
`libnss3`, `libasound2t64`, `libgbm1` and the X libraries it lists in
`ldd`). The Electron app has no way to take a command from outside, so its
command-to-request time can't be measured this way.

## Rust compared with Electron

| | Rust (opt-level "s") | Electron 45 |
|---|---|---|
| Download | 8.3 MB binary | 126 MB AppImage |
| Installed | 8.3 MB | 275 MB |
| Start to window, median | 77 to 99 ms | 266 ms |
| Idle memory, PSS | 59 MiB | 233 MiB |
| Idle memory, RSS | 114 MiB | 555 MiB |
| Processes | 1 | 6 |
| Command to request, median | 321 to 323 ms | not measurable |

The command-to-request median was 321 ms in one run and 323 ms in the
opt-level run below. The Rust start time varied between sessions (77 ms in one, 99 ms in
another, single runs from 71 to 133 ms); the range is given rather than one
figure.

## Optimisation level

The release profile already uses fat LTO, one codegen unit, `panic =
"abort"` and stripping. With those fixed:

| opt-level | Binary | Start, median | Idle PSS | Command to request, median |
|---|---|---|---|---|
| 3 | 12.0 MB | 77 ms | 60 MiB | 309 ms |
| "s" | 8.3 MB | 77 ms | 59 MiB | 323 ms |
| "z" | 7.9 MB | 105 ms | 59 MiB | 332 ms |

"s" is a third smaller than 3, with the same start and memory, and 14 ms
slower from command to request, inside a path that already waits 200 ms on
purpose. "z" saves another 0.4 MB but starts later and encodes slower. The
build uses "s".
