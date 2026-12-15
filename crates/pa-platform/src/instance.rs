//! One running overlay per user. The first start holds a lock file; on
//! Linux and macOS it also listens on a Unix socket next to it, so a
//! shortcut or a second start can send it a command.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::Command;

const LOCK: &str = "instance.lock";
#[cfg(unix)]
const SOCKET: &str = "instance.sock";
/// The longest line a command can take, with room to spare.
#[cfg(unix)]
const MAX_LINE: u64 = 64;
/// How long a sender may take to write its line. Senders write at once.
#[cfg(unix)]
const READ_TIMEOUT: Duration = Duration::from_millis(200);
/// How long a second start waits for the first one's socket.
const STARTING_WAIT: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(50);

/// The folder for the lock and the socket: `$XDG_RUNTIME_DIR/presenter-assist`
/// on Linux when set, otherwise `fallback` (the config folder).
pub fn runtime_dir(fallback: &Path) -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| cfg!(target_os = "linux") && !d.is_empty())
        .map(|d| PathBuf::from(d).join("presenter-assist"))
        .unwrap_or_else(|| fallback.to_path_buf())
}

/// The running overlay's claim. Dropping it lets another start take over.
#[derive(Debug)]
pub struct Instance {
    _lock: File,
    #[cfg(unix)]
    listener: std::os::unix::net::UnixListener,
    #[cfg(unix)]
    socket: PathBuf,
}

/// Becomes the running overlay, or returns `None` when one already runs.
pub fn claim(dir: &Path) -> io::Result<Option<Instance>> {
    create_private_dir(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => return Ok(None),
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    #[cfg(unix)]
    {
        let socket = dir.join(SOCKET);
        // Left behind by a crash; the lock shows no one is using it.
        match fs::remove_file(&socket) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = std::os::unix::net::UnixListener::bind(&socket)?;
        Ok(Some(Instance {
            _lock: lock,
            listener,
            socket,
        }))
    }
    #[cfg(not(unix))]
    Ok(Some(Instance { _lock: lock }))
}

impl Instance {
    /// Calls `on` with each command another process sends, on a thread of
    /// its own, until the process ends. Lines that are not a command are
    /// ignored.
    #[cfg(unix)]
    pub fn listen(&self, on: impl Fn(Command) + Send + 'static) -> io::Result<()> {
        use std::io::{BufRead, BufReader, Read};
        let listener = self.listener.try_clone()?;
        std::thread::Builder::new()
            .name("instance".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    // Errors such as running out of file descriptors last a
                    // while; don't spin on them.
                    let Ok(stream) = stream else {
                        std::thread::sleep(RETRY);
                        continue;
                    };
                    let mut line = String::new();
                    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
                    let _ = BufReader::new(stream.take(MAX_LINE)).read_line(&mut line);
                    if let Some(command) = Command::parse(&line) {
                        on(command);
                    }
                }
            })?;
        Ok(())
    }
}

#[cfg(unix)]
impl Drop for Instance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.socket);
    }
}

/// Sends `command` to the running overlay.
#[cfg(unix)]
pub fn send(dir: &Path, command: Command) -> io::Result<()> {
    use std::io::Write;
    let mut stream = std::os::unix::net::UnixStream::connect(dir.join(SOCKET))?;
    stream.write_all(format!("{}\n", command.name()).as_bytes())
}

/// Sends `command` to an overlay that has just started: it holds the lock a
/// moment before it listens, so this retries for a short while.
pub fn send_to_starting(dir: &Path, command: Command) -> io::Result<()> {
    let deadline = std::time::Instant::now() + STARTING_WAIT;
    loop {
        match send(dir, command) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(RETRY);
            }
            other => return other,
        }
    }
}

/// Commands can't reach a running overlay on Windows; its shortcuts are
/// handled inside it instead.
#[cfg(not(unix))]
pub fn send(_dir: &Path, _command: Command) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Presenter Assist is already running; use its shortcuts.",
    ))
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    fs::create_dir_all(dir)
}
