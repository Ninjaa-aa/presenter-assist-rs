//! Runs captures and model requests off the UI thread, one at a time.

use std::sync::mpsc::{Receiver, Sender, channel};

use pa_core::request::ImageSource;
use pa_core::{CoreError, Input, Jpeg, ModelClient, RequestKind, ScreenCapture, answer};

/// Work for the worker.
#[derive(Debug)]
pub enum Job {
    /// Capture and report [`Input::Captured`].
    Capture,
    /// Answer `kind`, capturing first if it needs a fresh picture.
    Answer {
        kind: RequestKind,
        image: Option<Jpeg>,
    },
}

/// What the worker reports.
#[derive(Debug)]
pub enum Event {
    /// The screen has been read; a stepped-aside overlay can come back.
    ScreenRead,
    /// A result for the overlay's state machine.
    Done(Input),
}

#[derive(Debug)]
pub struct Worker {
    jobs: Sender<Job>,
}

impl Worker {
    /// Starts the worker thread. `notify` runs after each event is queued
    /// on the returned receiver (the app uses it to wake the UI).
    pub fn spawn(
        mut capture: Box<dyn ScreenCapture>,
        model: Result<Box<dyn ModelClient>, CoreError>,
        notify: impl Fn() + Send + 'static,
    ) -> std::io::Result<(Self, Receiver<Event>)> {
        let (jobs, inbox) = channel::<Job>();
        let (events, outbox) = channel();
        std::thread::Builder::new()
            .name("worker".into())
            .spawn(move || {
                let send = |event| {
                    let _ = events.send(event);
                    notify();
                };
                for job in inbox {
                    let input = match job {
                        Job::Capture => {
                            let result = capture.capture();
                            send(Event::ScreenRead);
                            Input::Captured(result)
                        }
                        Job::Answer { kind, image } => {
                            let image = if kind.image_source() == ImageSource::Fresh {
                                let shot = capture.capture();
                                send(Event::ScreenRead);
                                shot.map(Some)
                            } else {
                                Ok(image)
                            };
                            Input::Answered(image.and_then(|image| match &model {
                                Ok(model) => answer(&kind, image.as_ref(), model.as_ref()),
                                Err(e) => Err(e.clone()),
                            }))
                        }
                    };
                    send(Event::Done(input));
                }
            })?;
        Ok((Self { jobs }, outbox))
    }

    pub fn run(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}
