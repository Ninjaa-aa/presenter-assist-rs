# Portals from Rust

Checked 15 December 2026.

## ScreenCast

The app calls `org.freedesktop.portal.ScreenCast` through `zbus` 5:
CreateSession, SelectSources, Start, OpenPipeWireRemote
(`crates/pa-capture/src/portal.rs`).

- `SelectSources` takes `types` (monitor), `cursor_mode` (hidden) and
  `persist_mode` 2, "persist until revoked". With a `restore_token` from an
  earlier session, GNOME restores the same screen without asking.
- A restore token is good for one restore; Start returns a new one, which
  the app saves for next time (the portal's persistence design, as
  described in the [KDE neon import of the portal change](https://invent.kde.org/neon/backports-focal/xdg-desktop-portal/commit/ab515cda45bc90d5ef80541ce10ca17bd299f1b3);
  persistence needs ScreenCast version 4, as
  [WebRTC's client](https://webrtc.googlesource.com/src/+/main/modules/desktop_capture/linux/wayland/screencast_portal.cc)
  checks).
- If restoring fails, GNOME shows its picker. The app waits 2 s for Start;
  longer means the picker is up, so it closes the request and tells the
  user to run `--setup-capture`.
- While the screen is locked, GNOME refuses new screen-cast sessions
  ("Session creation inhibited"), so captures fail until it is unlocked.
  Seen on the owner's laptop.
- Restore tokens are per app as the portal sees it. The Electron app's
  token wasn't reused; the Rust app asks once with `--setup-capture`.

**ashpd** (the Rust portal crate) has typed wrappers for all of this
([source](https://docs.rs/crate/ashpd/latest/source/src/desktop/screencast.rs)).
The app doesn't use it: a handful of calls in `zbus` directly, run under
`async-io`'s `block_on` on the capture thread, avoids pulling in an async
runtime.

## GlobalShortcuts

The GlobalShortcuts portal is implemented by GNOME since 48
([portal docs](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)).
An app not installed from Flathub has to register its app id first, and
GNOME asks the user to confirm the shortcuts. GNOME custom shortcuts
(see [shortcuts.md](shortcuts.md)) need neither, so the app uses those.
The headless session shows the portal process starting
`org.gnome.Settings.GlobalShortcutsProvider`, but the portal path was not
built or tested here.
