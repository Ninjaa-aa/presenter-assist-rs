//! The overlay's window on Linux runs through XWayland, where GNOME honours
//! the classic X11 hints that keep a window above others and out of the
//! keyboard focus. Wayland has no protocol GNOME supports for either.

use x11rb::connection::Connection;
use x11rb::properties::WmHints;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, PropMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::PlatformError;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_STATE_SKIP_PAGER,
        _NET_ACTIVE_WINDOW,
    }
}

const NET_WM_STATE_ADD: u32 = 1;
/// "Pager" source: the request comes from a tool acting for the user, which
/// GNOME does not refuse as focus stealing.
const SOURCE_PAGER: u32 = 2;

fn err(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::new("X11 window", e)
}

/// A handle on the overlay's X11 window, through a connection of our own.
#[derive(Debug)]
pub struct X11Window {
    conn: RustConnection,
    window: Window,
    root: Window,
    atoms: Atoms,
}

impl X11Window {
    pub fn new(window: Window) -> Result<Self, PlatformError> {
        let (conn, screen) = x11rb::connect(None).map_err(err)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn).map_err(err)?.reply().map_err(err)?;
        Ok(Self {
            conn,
            window,
            root,
            atoms,
        })
    }

    /// Never take keyboard focus, stay above other windows, and stay out of
    /// the taskbar, Alt+Tab and the overview. The window manager drops these
    /// states when the window unmaps, so call this again before each show.
    pub fn harden(&self) -> Result<(), PlatformError> {
        self.set_input(false)?;
        let states = [
            self.atoms._NET_WM_STATE_ABOVE,
            self.atoms._NET_WM_STATE_SKIP_TASKBAR,
            self.atoms._NET_WM_STATE_SKIP_PAGER,
        ];
        // Read when the window is mapped...
        self.conn
            .change_property32(
                PropMode::REPLACE,
                self.window,
                self.atoms._NET_WM_STATE,
                AtomEnum::ATOM,
                &states,
            )
            .map_err(err)?;
        // ...and asked for if it already is.
        for pair in states.chunks(2) {
            let second = pair.get(1).copied().unwrap_or(0);
            self.send_root(
                self.atoms._NET_WM_STATE,
                [NET_WM_STATE_ADD, pair[0], second, 1, 0],
            )?;
        }
        self.conn.flush().map_err(err)
    }

    /// Lets the window take keyboard focus and asks GNOME to give it, or
    /// takes that back. Only for typing where GNOME's private prompt is
    /// missing.
    pub fn accept_focus(&self, accept: bool) -> Result<(), PlatformError> {
        self.set_input(accept)?;
        if accept {
            let event = ClientMessageEvent::new(
                32,
                self.window,
                self.atoms._NET_ACTIVE_WINDOW,
                [SOURCE_PAGER, 0, 0, 0, 0],
            );
            self.conn
                .send_event(
                    false,
                    self.root,
                    EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                    event,
                )
                .map_err(err)?;
        }
        self.conn.flush().map_err(err)
    }

    fn set_input(&self, input: bool) -> Result<(), PlatformError> {
        let mut hints = WmHints::get(&self.conn, self.window)
            .map_err(err)?
            .reply()
            .map_err(err)?
            .unwrap_or_default();
        hints.input = Some(input);
        hints.set(&self.conn, self.window).map_err(err)?;
        Ok(())
    }

    fn send_root(&self, kind: u32, data: [u32; 5]) -> Result<(), PlatformError> {
        let event = ClientMessageEvent::new(32, self.window, kind, data);
        self.conn
            .send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                event,
            )
            .map_err(err)?;
        Ok(())
    }
}
