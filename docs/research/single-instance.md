# One instance and commands

Checked 15 December 2026.

- **Linux and macOS:** a lock file and a Unix socket, `instance.sock`, in
  `$XDG_RUNTIME_DIR/presenter-assist` (mode 700)
  (`crates/pa-platform/src/instance.rs`). The first process takes the lock
  and listens; `presenter-assist <command>` connects and sends one line. A
  second start sends `show` and exits, retrying for up to 2 s because the
  first start takes its lock a moment before it listens. Lines longer than
  64 bytes and unknown commands are ignored, and a sender gets 200 ms to
  write its line, so an idle connection can't hold up shortcuts. The
  folder's mode keeps other users out.
- **Windows:** the lock gives one instance; commands arrive through the
  hotkeys. Forwarding commands from the command line isn't built there.
- **A D-Bus name** was the other Linux option. A socket needs no bus
  policy and works the same on macOS.
- **Tested:** unit tests cover claim, send, takeover after a crash, junk on
  the socket and the folder mode; the session test checks a second start
  leaves one window and that commands work.
