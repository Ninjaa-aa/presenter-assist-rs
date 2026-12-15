# Presenter Assist

A small private overlay for your own presentations and work walkthroughs.
At a shortcut it reads your screen and shows a short explanation with
talking points, answers a question you type, or pulls the text off the
screen. It stays in a corner, above your slides, and doesn't take the focus
from the app you're presenting.

Written in Rust. It replaces an earlier Electron version: in the same test
session it shows its window in under 100 ms against 266 ms, and idles at
59 MiB against 233 MiB ([measurements](docs/measurements.md)).

**Scope:** presentations and work walkthroughs only. It has no features for
interviews, exams, proctoring or assessment software, and won't take them.

## What it does

| Mode | Shortcut | Command |
|---|---|---|
| Explain the screen | Ctrl+Alt+Enter | `presenter-assist explain` |
| Type a question about the screen | Ctrl+Alt+A | `presenter-assist ask` |
| Capture now, ask about it next | Ctrl+Alt+C, then Ctrl+Alt+A | `presenter-assist capture` |
| Pull the text and data off the screen | Ctrl+Alt+X | `presenter-assist extract` |
| Type a question without the screen | Ctrl+Alt+Shift+A | `presenter-assist ask-only` |
| Let the card take clicks, or not | Ctrl+Alt+Space | `presenter-assist click` |
| Hide or show the card | Ctrl+Alt+H | `presenter-assist card` |
| Quit | Ctrl+Alt+Q | `presenter-assist quit` |

A held capture shows as a thumbnail on the card. The next typed question
uses it; pressing Esc in the question box drops it. When the card takes clicks, every mode is also a
button.

## Hiding the overlay from screen shares

| Platform | Hidden from shares | How |
|---|---|---|
| GNOME on Linux | With [gnome-hide-from-capture](https://github.com/Ninjaa-aa/gnome-hide-from-capture) installed | A patched Mutter leaves the window out of the screen cast and draws what's behind it. The extension also keeps it out of Alt+Tab, the overview and the dock, and lets you type without moving focus. |
| GNOME without it | No | The overlay is visible to viewers. The card says so. |
| Windows 10 2004 and later | Yes | The window asks Windows to leave it out of captures. |
| macOS | Not reliably | Since macOS 15, apps that capture with ScreenCaptureKit, which most meeting apps use, can still see the window, and Apple offers no public way to prevent it. |

`hiddenFromCapture` is on by default. With it on and the extension
running, the card never takes clicks, so nothing you do can focus it; you
work by shortcut. Elsewhere, Ctrl+Alt+Space switches the card between
passing clicks through and taking them.

**Typing.** With gnome-hide-from-capture, Ctrl+Alt+A opens a text box drawn
by GNOME Shell. It's left out of the share, and the app you present keeps
its focus. Without it, the card takes the focus while you type, which
viewers can notice, then gives it back.

## Install

### Linux

Needs a GNOME or other X11-capable desktop. On GNOME's Wayland session the
overlay runs through XWayland, which Ubuntu installs by default.

```sh
scripts/cargo.sh build --release --locked     # builds in Docker; see Build
scripts/install-linux.sh                       # into ~/.local, no sudo
presenter-assist shortcuts install             # the GNOME keyboard shortcuts
presenter-assist --setup-capture               # pick your screen once
```

`--setup-capture` shows GNOME's screen picker once. Pick the screen you
present and click Share. Later captures use that choice with no dialog.
Run it again after changing monitors, or if the card asks you to.
`presenter-assist --check-capture` takes one capture to test it.

To keep the overlay out of screen shares, install
[gnome-hide-from-capture](https://github.com/Ninjaa-aa/gnome-hide-from-capture)
and add `presenter-assist` to its apps to hide, in its settings window
(`gnome-extensions prefs hide-from-capture@ninjaa-aa.github.io`) or with:

```sh
gsettings --schemadir ~/.local/share/gnome-shell/extensions/hide-from-capture@ninjaa-aa.github.io/schemas \
    set org.gnome.shell.extensions.hide-from-capture hidden-apps "['presenter-assist']"
```

Then start Presenter Assist again. At start it asks the extension whether
it is on the list; if not, the card says it isn't hidden and why.

To remove it: `scripts/install-linux.sh --remove`. That also removes the
shortcuts.

### Windows and macOS

Build with `cargo build --release --locked` and run
`target/release/presenter-assist`. The shortcuts are registered while it
runs. On macOS, allow Screen Recording the first time. On Windows the app
opens no console, and commands from the command line (`presenter-assist
explain`) aren't supported; use the shortcuts. Installers aren't made yet.

## Set up a model

The first start writes a config file:

- Linux: `~/.config/presenter-assist/config.json`
- Windows: `%APPDATA%\presenter-assist\config.json`
- macOS: `~/Library/Application Support/presenter-assist/config.json`

```json
{
  "provider": "anthropic",
  "model": "",
  "apiKey": "",
  "baseUrl": "",
  "hiddenFromCapture": true
}
```

- `provider`: `anthropic` (the default), `gemini` or `openai` (any
  OpenAI-compatible server, such as Ollama on `http://localhost:11434/v1`).
  With no Anthropic key but `GEMINI_API_KEY` set, it uses Gemini.
- `model`: leave empty for the default (`claude-haiku-5-5`,
  `gemini-2.5-flash`, `llama3.2-vision`).
- `apiKey`: or set `ANTHROPIC_API_KEY` or `GEMINI_API_KEY` in the
  environment instead.
- `baseUrl`: for `openai` only. It must be `https`, unless it's localhost.

## What leaves your computer

Only when you ask, with a shortcut or a button: a JPEG of your screen (at
most 1568 px wide) and your question go to the provider you configured.
Ask-only sends just the text. Nothing is sent on a timer, and screenshots
and answers aren't saved to disk. The config file is readable only by you.
See [SECURITY.md](SECURITY.md).

## Build

Everything builds in an Ubuntu 26.04 LTS container with Rust 1.100.1, so
you need only Docker:

```sh
docker build --target build -t pa-rs-build:26.04 ci/
scripts/cargo.sh test --workspace --locked
scripts/cargo.sh build --release --locked
```

With Rust installed, plain `cargo` works too. Linux builds need
`libpipewire-0.3-dev`, `libclang-dev` and `pkg-config`.

## Tests

- `cargo test`: the rules, storage, providers (against a local server),
  frame encoding and platform helpers.
- `tests/gnome/run.sh stock`: runs the overlay in a headless GNOME Shell 50
  with XWayland and the screen-sharing portal. It checks the window stays
  above (fullscreen windows too), out of Alt+Tab, the overview and the
  dock, never takes focus, and sends the right request in every mode.
- `HFC_REPO=<gnome-hide-from-capture checkout> tests/gnome/run.sh patched`:
  the same with the patched Mutter and the extension. It also checks the
  overlay and its text box are absent from the screen cast, clicks pass
  through, and typing moves no focus.

**Not in CI:** the patched GNOME run, which needs packages built from
gnome-hide-from-capture, and anything on a real desktop or with a real
model. Windows and macOS are built, linted and unit-tested in CI, but
capture and hiding haven't been tried on real machines.

## Project layout

| Crate | Job |
|---|---|
| `pa-core` | The rules: requests, prompts, config, the overlay's state machine. No I/O. |
| `pa-store` | The config file and the saved screen choice. |
| `pa-providers` | Anthropic, Gemini and OpenAI-compatible APIs on one HTTP layer. |
| `pa-capture` | Screen capture: the ScreenCast portal, X11, Windows and macOS, one encoder. |
| `pa-platform` | Commands and shortcuts, one running instance, window rules. |
| `presenter-assist` | The app: the card, and applying the core's decisions to the window. |

The reasons for each choice are in [docs/decisions.md](docs/decisions.md),
and the research behind them in [docs/research/](docs/research/).

## Licence

MIT OR Apache-2.0, at your option.

This software is based in part on the work of the Independent JPEG Group
(through the `jpeg-encoder` crate, whose licence asks for this notice).
