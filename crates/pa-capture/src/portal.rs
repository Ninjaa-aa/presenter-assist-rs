//! Capture through the ScreenCast portal (Wayland), as the Electron version's
//! capture/grab.py does: pick the screen once (`setup`), then reuse the saved
//! choice with no dialog. If GNOME forgot the choice, its picker is closed
//! after [`RESTORE_WAIT`] so it never stays up during a share.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use futures_lite::{StreamExt, future};
use pa_core::{Jpeg, ScreenCapture};
use pa_store::Store;
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value};
use zbus::{Connection, Proxy};

use crate::{CaptureError, pipewire};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const SCREENCAST: &str = "org.freedesktop.portal.ScreenCast";
/// A restored session answers at once; longer means GNOME shows its picker.
pub const RESTORE_WAIT: Duration = Duration::from_secs(2);
/// How long to wait for the first frame of the stream.
const FRAME_WAIT: Duration = Duration::from_secs(5);
/// The most a capture with the saved choice may take, so a portal that
/// stops answering can't leave the overlay busy for good.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(15);

const SOURCE_MONITOR: u32 = 1;
const CURSOR_HIDDEN: u32 = 1;
const PERSIST_UNTIL_REVOKED: u32 = 2;

type Results = HashMap<String, OwnedValue>;

/// Captures the screen chosen at setup.
#[derive(Debug)]
pub struct PortalCapture {
    store: Store,
}

impl PortalCapture {
    pub fn new(store: Store) -> Self {
        Self { store }
    }
}

impl ScreenCapture for PortalCapture {
    fn capture(&mut self) -> Result<Jpeg, pa_core::CoreError> {
        let token = self.store.restore_token().ok_or(CaptureError::NotSetUp)?;
        let _lock = self.store.lock_capture().map_err(CaptureError::from)?;
        Ok(async_io::block_on(future::or(
            capture(&self.store, Some(&token)),
            async {
                async_io::Timer::after(CAPTURE_TIMEOUT).await;
                // Dropping the connection ends the portal session.
                Err(CaptureError::Backend(format!(
                    "the screen-sharing portal did not answer within {} seconds",
                    CAPTURE_TIMEOUT.as_secs()
                )))
            },
        ))?)
    }
}

/// Shows GNOME's screen picker once and saves the choice.
pub fn setup(store: &Store) -> Result<String, CaptureError> {
    let _lock = store.lock_capture()?;
    async_io::block_on(capture(store, None))?;
    Ok(format!(
        "Screen choice saved in {}. Captures will now show no dialog.",
        store.dir().display()
    ))
}

/// Runs one portal session: create, select the monitor, start, and save the
/// new restore token. With a saved `token` it restores that choice and grabs
/// a frame; without one GNOME shows its picker and nothing is grabbed. The
/// session is always closed.
async fn capture(store: &Store, token: Option<&str>) -> Result<Jpeg, CaptureError> {
    let portal = Portal::connect().await?;
    let session = portal.create_session().await?;
    let result = run_session(&portal, &session, store, token).await;
    portal.close_session(&session).await;
    result
}

async fn run_session(
    portal: &Portal,
    session: &OwnedObjectPath,
    store: &Store,
    token: Option<&str>,
) -> Result<Jpeg, CaptureError> {
    let (handle, mut options) = Portal::options();
    options.insert("types", Value::from(SOURCE_MONITOR));
    options.insert("multiple", Value::from(false));
    options.insert("cursor_mode", Value::from(CURSOR_HIDDEN));
    options.insert("persist_mode", Value::from(PERSIST_UNTIL_REVOKED));
    if let Some(token) = token {
        options.insert("restore_token", Value::from(token));
    }
    portal
        .request("SelectSources", &handle, &(session, options), None)
        .await?;

    let (handle, options) = Portal::options();
    let wait = token.map(|_| RESTORE_WAIT);
    let results = portal
        .request("Start", &handle, &(session, "", options), wait)
        .await?;
    if let Some(new_token) = results
        .get("restore_token")
        .and_then(|v| v.downcast_ref::<String>().ok())
    {
        store.save_restore_token(&new_token)?;
    }
    // The token is saved first: GNOME replaces the old one on every start,
    // so a failed grab must not lose the screen choice.
    if token.is_none() {
        return Ok(Jpeg::new(Vec::new(), 0, 0));
    }
    let node = first_stream_node(&results).ok_or(CaptureError::NoFrame)?;
    let fd: OwnedFd = portal
        .screencast
        .call(
            "OpenPipeWireRemote",
            &(session, HashMap::<&str, Value<'_>>::new()),
        )
        .await
        .map_err(backend)?;
    // This runs on the capture worker, so blocking here blocks nothing else.
    pipewire::grab_jpeg(fd.into(), node, FRAME_WAIT)
}

/// The PipeWire node id of the first stream in Start's results.
fn first_stream_node(results: &Results) -> Option<u32> {
    let streams = results.get("streams")?;
    let Value::Array(array) = &**streams else {
        return None;
    };
    array.iter().find_map(|stream| match stream {
        Value::Structure(s) => match s.fields().first()? {
            Value::U32(node) => Some(*node),
            _ => None,
        },
        _ => None,
    })
}

fn backend(e: impl std::fmt::Display) -> CaptureError {
    CaptureError::Backend(e.to_string())
}

struct Portal {
    connection: Connection,
    screencast: Proxy<'static>,
    sender: String,
}

static NEXT_TOKEN: AtomicU32 = AtomicU32::new(0);

impl Portal {
    async fn connect() -> Result<Self, CaptureError> {
        let connection = Connection::session().await.map_err(backend)?;
        let screencast = Proxy::new(&connection, DESTINATION, PORTAL_PATH, SCREENCAST)
            .await
            .map_err(backend)?;
        let sender = connection
            .unique_name()
            .map(|n| n.trim_start_matches(':').replace('.', "_"))
            .ok_or_else(|| CaptureError::Backend("no D-Bus name".into()))?;
        Ok(Self {
            connection,
            screencast,
            sender,
        })
    }

    fn token() -> String {
        format!(
            "presenter_assist_{}_{}",
            std::process::id(),
            NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// A fresh handle token and options holding it.
    fn options() -> (String, HashMap<&'static str, Value<'static>>) {
        let handle = Self::token();
        let options = HashMap::from([("handle_token", Value::from(handle.clone()))]);
        (handle, options)
    }

    async fn create_session(&self) -> Result<OwnedObjectPath, CaptureError> {
        let (handle, mut options) = Self::options();
        options.insert("session_handle_token", Value::from(Self::token()));
        let results = self
            .request("CreateSession", &handle, &(options,), None)
            .await?;
        results
            .get("session_handle")
            .and_then(|v| match &**v {
                Value::Str(s) => ObjectPath::try_from(s.as_str())
                    .ok()
                    .map(OwnedObjectPath::from),
                Value::ObjectPath(p) => Some(OwnedObjectPath::from(p.clone())),
                _ => None,
            })
            .ok_or_else(|| CaptureError::Backend("the portal returned no session".into()))
    }

    async fn close_session(&self, session: &OwnedObjectPath) {
        let proxy = Proxy::new(
            &self.connection,
            DESTINATION,
            session.as_ref(),
            "org.freedesktop.portal.Session",
        );
        if let Ok(proxy) = proxy.await {
            let _ = proxy.call_method("Close", &()).await;
        }
    }

    /// Calls a ScreenCast method and waits for its Request's Response. With
    /// `wait`, a Response that takes longer means a dialog is showing: the
    /// Request is closed and [`CaptureError::PickerShown`] returned.
    async fn request<B>(
        &self,
        method: &str,
        handle: &str,
        body: &B,
        wait: Option<Duration>,
    ) -> Result<Results, CaptureError>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
    {
        let path = format!("{PORTAL_PATH}/request/{}/{handle}", self.sender);
        let request = Proxy::new(
            &self.connection,
            DESTINATION,
            path,
            "org.freedesktop.portal.Request",
        )
        .await
        .map_err(backend)?;
        // Subscribe before calling, so a fast Response is not missed.
        let mut responses = request.receive_signal("Response").await.map_err(backend)?;
        self.screencast
            .call_method(method, body)
            .await
            .map_err(backend)?;
        let response = async { Ok(responses.next().await) };
        let message = match wait {
            None => response.await,
            Some(wait) => {
                future::or(response, async {
                    async_io::Timer::after(wait).await;
                    Err(())
                })
                .await
            }
        };
        let Ok(message) = message else {
            let _ = request.call_method("Close", &()).await;
            return Err(CaptureError::PickerShown);
        };
        let message =
            message.ok_or_else(|| CaptureError::Backend("the portal closed the request".into()))?;
        let (code, results): (u32, Results) = message.body().deserialize().map_err(backend)?;
        match code {
            0 => Ok(results),
            1 => Err(CaptureError::Cancelled),
            _ => Err(CaptureError::Backend(format!(
                "the portal refused {method}"
            ))),
        }
    }
}
