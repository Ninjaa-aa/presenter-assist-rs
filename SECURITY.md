# Security

## Reporting a problem

Please report security problems privately, through GitHub's "Report a
vulnerability" on this repository, not in a public issue.

## What the app does with your data

- **Screenshots and questions** go only to the model provider you
  configured, and only when you ask with a shortcut or a button. A JPEG of
  the screen (at most 1568 px wide) goes with explain, extract and
  questions about the screen; ask-only sends just the text. Nothing is
  sent on a timer.
- **Nothing is saved** except the config file and GNOME's saved screen
  choice (a portal token, not an image). Screenshots and answers stay in
  memory.
- **Plain HTTP** is refused for any provider except one on localhost, so a
  screenshot never crosses a network unencrypted.
- **Redirects aren't followed**, so the key header can't be carried to
  another address. A redirect shows as an error.

## API keys

- Keys come from the environment (`ANTHROPIC_API_KEY`, `GEMINI_API_KEY`) or
  the config file. On Linux and macOS the config folder is mode 700 and the
  file mode 600. Windows relies on the folder in `%APPDATA%` being private
  to your account.
- Keys are never printed: the key type's debug output is `***`.

## Local commands

On Linux and macOS, `presenter-assist <command>` reaches the running app
through a socket in a folder only you can open (mode 700). It accepts only
the known command names.

## Hidden overlays

Keeping a window out of screen shares could be misused. This project is for
presentations and work walkthroughs, and on GNOME the hiding is done by
gnome-hide-from-capture, which the computer's owner installs and controls.
The project won't add features aimed at interviews, exams, proctoring or
assessment software.
