//! Takes one frame from a PipeWire stream (the portal's screen cast).

use std::cell::RefCell;
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::time::Duration;

use pa_core::Jpeg;
use pipewire as pw;
use pw::spa;
use pw::spa::param::video::{VideoFormat, VideoInfoRaw};
use pw::spa::pod::Pod;

use crate::CaptureError;
use crate::encode::{FrameRef, PixelFormat, encode_frame};

type Outcome = Rc<RefCell<Option<Result<Jpeg, CaptureError>>>>;

struct State {
    format: VideoInfoRaw,
    outcome: Outcome,
    max_width: u32,
}

/// Connects to the PipeWire remote `fd`, takes the first frame of `node`
/// with picture data, and encodes it. Gives up after `timeout`.
pub fn grab_jpeg(
    fd: OwnedFd,
    node: u32,
    timeout: Duration,
    max_width: u32,
) -> Result<Jpeg, CaptureError> {
    pw::init();
    let pw_err = |e: pw::Error| CaptureError::Backend(format!("PipeWire: {e}"));
    let mainloop = pw::main_loop::MainLoopRc::new(None).map_err(pw_err)?;
    let context = pw::context::ContextRc::new(&mainloop, None).map_err(pw_err)?;
    let core = context.connect_fd_rc(fd, None).map_err(pw_err)?;
    let stream = pw::stream::StreamBox::new(
        &core,
        "presenter-assist",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(pw_err)?;

    let outcome: Outcome = Rc::default();
    let state = State {
        format: VideoInfoRaw::default(),
        outcome: outcome.clone(),
        max_width,
    };
    let quit = mainloop.clone();
    let _listener = stream
        .add_local_listener_with_user_data(state)
        .param_changed(|_, state, id, param| {
            if id == spa::param::ParamType::Format.as_raw()
                && let Some(param) = param
            {
                let _ = state.format.parse(param);
            }
        })
        .process(move |stream, state| {
            if state.outcome.borrow().is_some() {
                return;
            }
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let (size, offset, stride) = {
                let chunk = data.chunk();
                (
                    chunk.size() as usize,
                    chunk.offset() as usize,
                    chunk.stride(),
                )
            };
            // Mutter sends empty buffers when only the pointer moved.
            if size == 0 || stride <= 0 {
                return;
            }
            let Some(format) = pixel_format(state.format.format()) else {
                *state.outcome.borrow_mut() =
                    Some(Err(CaptureError::Backend("unexpected pixel format".into())));
                quit.quit();
                return;
            };
            let Some(bytes) = data.data() else { return };
            let Some(bytes) = bytes.get(offset..offset.saturating_add(size)) else {
                return;
            };
            let video = state.format.size();
            let frame = FrameRef {
                width: video.width,
                height: video.height,
                stride: stride as usize,
                format,
                data: bytes,
            };
            *state.outcome.borrow_mut() = Some(encode_frame(frame, state.max_width));
            quit.quit();
        })
        .register()
        .map_err(pw_err)?;

    let format_pod = format_pod()?;
    let mut params = [Pod::from_bytes(&format_pod).ok_or(CaptureError::BadFrame)?];
    stream
        .connect(
            spa::utils::Direction::Input,
            Some(node),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(pw_err)?;

    let stop = mainloop.clone();
    let timer = mainloop.loop_().add_timer(move |_| stop.quit());
    let _ = timer.update_timer(Some(timeout), None);
    mainloop.run();
    let _ = stream.disconnect();
    outcome
        .borrow_mut()
        .take()
        .unwrap_or(Err(CaptureError::NoFrame))
}

fn pixel_format(format: VideoFormat) -> Option<PixelFormat> {
    match format {
        VideoFormat::BGRx | VideoFormat::BGRA => Some(PixelFormat::Bgrx),
        VideoFormat::RGBx | VideoFormat::RGBA => Some(PixelFormat::Rgbx),
        _ => None,
    }
}

/// Raw video in the 4-byte formats [`encode_frame`] reads, any size and rate.
/// Without modifiers, Mutter sends shared-memory buffers the CPU can read.
fn format_pod() -> Result<Vec<u8>, CaptureError> {
    use spa::param::format::{FormatProperties, MediaSubtype, MediaType};
    let object = spa::pod::object!(
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        spa::pod::property!(
            FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA
        ),
        spa::pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 1920,
                height: 1080
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 16384,
                height: 16384
            }
        ),
        spa::pod::property!(
            FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            spa::utils::Fraction { num: 30, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction {
                num: 1000,
                denom: 1
            }
        ),
    );
    spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(object),
    )
    .map(|(cursor, _)| cursor.into_inner())
    .map_err(|e| CaptureError::Backend(format!("PipeWire format: {e:?}")))
}
