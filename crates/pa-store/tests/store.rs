#![allow(clippy::unwrap_used, clippy::expect_used)] // Test code: a panic is the failure report.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use pa_store::Store;

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn store(root: &Path) -> Store {
    Store::at(
        root.join("presenter-assist"),
        Some(root.join("Presenter Assist/config.json")),
    )
}

#[test]
fn first_run_writes_a_private_template() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    let loaded = s.load_config();
    assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
    let text = fs::read_to_string(s.config_path()).unwrap();
    for key in [
        "provider",
        "model",
        "apiKey",
        "baseUrl",
        "hiddenFromCapture",
    ] {
        assert!(text.contains(key), "{key} missing from {text}");
    }
    assert_eq!(loaded.raw.provider.as_deref(), Some("anthropic"));
    #[cfg(unix)]
    {
        assert_eq!(mode(&s.config_path()), 0o600);
        assert_eq!(mode(s.dir()), 0o700);
    }
}

#[cfg(unix)]
#[test]
fn an_open_config_is_made_private() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    fs::create_dir_all(s.dir()).unwrap();
    fs::write(s.config_path(), r#"{"provider":"gemini"}"#).unwrap();
    fs::set_permissions(s.config_path(), fs::Permissions::from_mode(0o644)).unwrap();
    let loaded = s.load_config();
    assert_eq!(mode(&s.config_path()), 0o600);
    assert_eq!(loaded.raw.provider.as_deref(), Some("gemini"));
}

#[test]
fn a_broken_config_gives_defaults_and_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    fs::create_dir_all(s.dir()).unwrap();
    fs::write(s.config_path(), "{ not json").unwrap();
    let loaded = s.load_config();
    assert_eq!(loaded.raw, pa_core::RawConfig::default());
    assert_eq!(loaded.notes.len(), 1);
    assert!(
        loaded.notes[0].contains("config.json"),
        "{}",
        loaded.notes[0]
    );
    assert_eq!(fs::read_to_string(s.config_path()).unwrap(), "{ not json");
}

#[test]
fn a_config_with_wrong_types_gives_defaults() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    fs::create_dir_all(s.dir()).unwrap();
    fs::write(s.config_path(), r#"{"hiddenFromCapture":"yes"}"#).unwrap();
    let loaded = s.load_config();
    assert_eq!(loaded.raw, pa_core::RawConfig::default());
    assert_eq!(loaded.notes.len(), 1);
}

#[test]
fn the_electron_config_is_imported_once() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    let legacy = root.path().join("Presenter Assist/config.json");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(
        &legacy,
        r#"{"provider":"gemini","apiKey":"k","hiddenFromCapture":true}"#,
    )
    .unwrap();

    let loaded = s.load_config();
    assert_eq!(loaded.raw.provider.as_deref(), Some("gemini"));
    assert_eq!(loaded.raw.hidden_from_capture, Some(true));
    assert!(loaded.notes[0].contains("Imported"));

    fs::write(s.config_path(), r#"{"provider":"openai"}"#).unwrap();
    let loaded = s.load_config();
    assert_eq!(loaded.raw.provider.as_deref(), Some("openai"));
    assert!(loaded.notes.is_empty());
}

#[test]
fn restore_token_round_trip() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    assert_eq!(s.restore_token(), None);
    s.save_restore_token("abc-123").unwrap();
    assert_eq!(s.restore_token().as_deref(), Some("abc-123"));
    s.save_restore_token("def-456").unwrap();
    assert_eq!(s.restore_token().as_deref(), Some("def-456"));
    #[cfg(unix)]
    assert_eq!(mode(&s.dir().join("restore-token")), 0o600);
}

#[test]
fn a_leftover_temp_file_does_not_replace_the_token() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    s.save_restore_token("good").unwrap();
    fs::write(s.dir().join("restore-token.tmp"), "half").unwrap();
    assert_eq!(s.restore_token().as_deref(), Some("good"));
}

#[test]
fn capture_lock_is_exclusive() {
    let root = tempfile::tempdir().unwrap();
    let s = store(root.path());
    let held = s.lock_capture().unwrap();
    let other = fs::OpenOptions::new()
        .write(true)
        .open(s.dir().join("capture.lock"))
        .unwrap();
    assert!(other.try_lock().is_err());
    drop(held);
    assert!(other.try_lock().is_ok());
}
