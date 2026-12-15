#![allow(clippy::unwrap_used, clippy::expect_used)] // Test code: a panic is the failure report.

use pa_platform::Command;
use pa_platform::command::{hotkey_notation, key_label};

#[test]
fn every_command_round_trips_by_name() {
    for (command, _) in Command::SHORTCUTS {
        assert_eq!(Command::parse(command.name()), Some(command));
    }
    assert_eq!(Command::parse("show\n"), Some(Command::Show));
    assert_eq!(Command::parse("rm -rf"), None);
    assert_eq!(Command::parse(""), None);
}

#[test]
fn shortcuts_are_unique_and_avoid_gnome_defaults() {
    let bindings: Vec<_> = Command::SHORTCUTS
        .iter()
        .map(|(_, b)| b.to_ascii_lowercase())
        .collect();
    for (i, b) in bindings.iter().enumerate() {
        assert!(!bindings[i + 1..].contains(b), "{b} is used twice");
        // Ubuntu opens a terminal on Ctrl+Alt+T; GNOME locks on Super+L.
        assert_ne!(b, "<control><alt>t");
        assert!(b.starts_with("<control><alt>"), "{b}");
    }
}

#[test]
fn bindings_read_as_people_write_them() {
    assert_eq!(key_label("<Control><Alt>Return"), "Ctrl+Alt+Enter");
    assert_eq!(key_label("<Control><Alt><Shift>a"), "Ctrl+Alt+Shift+A");
    assert_eq!(Command::Explain.key().as_deref(), Some("Ctrl+Alt+Enter"));
    assert_eq!(Command::Show.key(), None);
}

#[test]
fn bindings_convert_for_global_hotkey() {
    assert_eq!(hotkey_notation("<Control><Alt>Return"), "control+alt+Enter");
    assert_eq!(hotkey_notation("<Control><Alt>space"), "control+alt+Space");
    assert_eq!(
        hotkey_notation("<Control><Alt><Shift>a"),
        "control+alt+shift+A"
    );
}

#[cfg(target_os = "linux")]
mod gnome {
    use pa_platform::gnome_shortcuts::{format_strv, is_ours, parse_strv, quote, shell_quote};

    #[test]
    fn reads_what_gsettings_prints() {
        assert_eq!(parse_strv("@as []\n"), Some(vec![]));
        assert_eq!(parse_strv("[]"), Some(vec![]));
        assert_eq!(
            parse_strv("['/a/b/', '/c/']\n"),
            Some(vec!["/a/b/".to_owned(), "/c/".to_owned()])
        );
        assert_eq!(
            parse_strv(r#"['it\'s', "two"]"#),
            Some(vec!["it's".to_owned(), "two".to_owned()])
        );
        assert_eq!(parse_strv("['unterminated]"), None);
        assert_eq!(parse_strv("nonsense"), None);
    }

    #[test]
    fn writes_what_gsettings_reads() {
        let items = vec!["/a/".to_owned(), "it's \\ odd".to_owned()];
        assert_eq!(parse_strv(&format_strv(&items)), Some(items));
        assert_eq!(format_strv(&[]), "@as []");
        assert_eq!(quote("a'b"), r"'a\'b'");
    }

    #[test]
    fn only_our_own_shortcuts_count_as_ours() {
        let base = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/";
        assert!(is_ours(&format!("{base}presenter-assist-explain/")));
        assert!(is_ours(&format!("{base}presenter-assist-ask-only/")));
        // Another app whose entry merely starts with the same name.
        assert!(!is_ours(&format!("{base}presenter-assist-mobile/")));
        assert!(!is_ours(&format!("{base}flameshot/")));
        assert!(!is_ours("/elsewhere/presenter-assist-explain/"));
    }

    #[test]
    fn program_paths_are_one_shell_word() {
        assert_eq!(
            shell_quote("/opt/My Apps/presenter-assist"),
            "'/opt/My Apps/presenter-assist'"
        );
        assert_eq!(shell_quote("/x/it's"), r"'/x/it'\''s'");
    }
}

#[cfg(unix)]
mod instance {
    use std::sync::mpsc;
    use std::time::Duration;

    use pa_platform::Command;
    use pa_platform::instance::{claim, send, send_to_starting};

    #[test]
    fn one_instance_runs_and_receives_commands() {
        let dir = tempfile::tempdir().unwrap();
        let first = claim(dir.path()).unwrap().expect("the first start runs");
        assert!(
            claim(dir.path()).unwrap().is_none(),
            "a second start must not"
        );

        let (tx, rx) = mpsc::channel();
        first.listen(move |c| tx.send(c).unwrap()).unwrap();
        send(dir.path(), Command::Explain).unwrap();
        send(dir.path(), Command::Quit).unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Command::Explain
        );
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Command::Quit
        );

        drop(first);
        assert!(
            send(dir.path(), Command::Explain).is_err(),
            "the socket goes with the instance"
        );
        assert!(
            claim(dir.path()).unwrap().is_some(),
            "a later start takes over"
        );
    }

    #[test]
    fn junk_on_the_socket_is_ignored() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let first = claim(dir.path()).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        first.listen(move |c| tx.send(c).unwrap()).unwrap();
        let mut s =
            std::os::unix::net::UnixStream::connect(dir.path().join("instance.sock")).unwrap();
        let _ = s.write_all(&[b'x'; 10_000]); // The overlay may hang up first.
        drop(s);
        send(dir.path(), Command::ToggleCard).unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Command::ToggleCard
        );
    }

    #[test]
    fn a_second_start_waits_for_the_first_to_listen() {
        // The first start holds the lock a moment before its socket exists.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();
        let (tx, rx) = mpsc::channel();
        let first = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let instance = claim(&path).unwrap().unwrap();
            instance.listen(move |c| tx.send(c).unwrap()).unwrap();
            instance
        });
        assert!(send(dir.path(), Command::Show).is_err());
        send_to_starting(dir.path(), Command::Show).unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Command::Show
        );
        drop(first.join().unwrap());
    }

    #[test]
    fn an_idle_connection_does_not_hold_up_commands() {
        let dir = tempfile::tempdir().unwrap();
        let first = claim(dir.path()).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        first.listen(move |c| tx.send(c).unwrap()).unwrap();
        let _idle =
            std::os::unix::net::UnixStream::connect(dir.path().join("instance.sock")).unwrap();
        let sent = std::time::Instant::now();
        send(dir.path(), Command::Explain).unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            Command::Explain
        );
        assert!(
            sent.elapsed() < Duration::from_millis(500),
            "{:?}",
            sent.elapsed()
        );
    }

    #[test]
    fn the_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rt");
        let _first = claim(&path).unwrap().unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
}
