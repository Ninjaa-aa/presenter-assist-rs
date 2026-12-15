//! Developer tool: take one capture and write it as a JPEG.
//!
//!     cargo run -p pa-capture --example capture -- <out.jpg> [store-dir]
//!
//! With a store dir, the saved screen choice is read from (and the new one
//! written to) that folder instead of the app's config folder.

use std::path::PathBuf;
use std::time::Instant;

use pa_store::Store;

fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(out) = args.next() else {
        eprintln!("usage: capture <out.jpg> [store-dir]");
        return std::process::ExitCode::from(2);
    };
    let store = match args.next() {
        Some(dir) => Store::at(PathBuf::from(dir), None),
        None => match Store::open() {
            Ok(store) => store,
            Err(e) => {
                eprintln!("{e}");
                return std::process::ExitCode::FAILURE;
            }
        },
    };
    let wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
    let mut capture = pa_capture::for_session(store, wayland);
    let started = Instant::now();
    match capture.capture() {
        Ok(jpeg) => {
            if let Err(e) = std::fs::write(&out, jpeg.bytes()) {
                eprintln!("{e}");
                return std::process::ExitCode::FAILURE;
            }
            eprintln!(
                "{}x{} in {:?} -> {out}",
                jpeg.width,
                jpeg.height,
                started.elapsed()
            );
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
