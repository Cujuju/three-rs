//! A view and the work it waits for, as one value to drop.

use std::cell::RefCell;
use std::future::{poll_fn, Future};
use std::rc::Rc;
use std::task::{Poll, Waker};

use wasm_bindgen_futures::spawn_local;

use super::{Error, Running};

type Startup = std::pin::Pin<Box<dyn Future<Output = Result<Running, Error>>>>;

struct Mount {
    /// `None` while it is being polled and once it has finished.
    startup: Option<Startup>,
    /// Wakes the task below, so that it ends when the view is dropped.
    waiter: Option<Waker>,
    running: Option<Running>,
}

impl Drop for Mount {
    fn drop(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            waiter.wake();
        }
    }
}

/// A view that is starting or running. Dropping it stops the frames, removes
/// every listener and gives the canvas back, or cancels a start that is still
/// waiting, even on a promise that never settles.
pub struct View(Rc<RefCell<Mount>>);

impl View {
    /// Runs `startup`, which loads what the view needs and ends in
    /// [`Canvas::run`](super::Canvas::run). `on_error` gets its error.
    pub fn mount(
        startup: impl Future<Output = Result<Running, Error>> + 'static,
        on_error: impl FnOnce(Error) + 'static,
    ) -> Self {
        let mount = Rc::new(RefCell::new(Mount {
            startup: Some(Box::pin(startup)),
            waiter: None,
            running: None,
        }));
        let weak = Rc::downgrade(&mount);
        spawn_local(async move {
            let result = poll_fn(|cx| {
                let Some(mount) = weak.upgrade() else {
                    return Poll::Ready(None);
                };
                let mut startup = mount
                    .borrow_mut()
                    .startup
                    .take()
                    .expect("three-rs-web: pending startup");
                match startup.as_mut().poll(cx) {
                    Poll::Pending => {
                        let mut state = mount.borrow_mut();
                        state.waiter = Some(cx.waker().clone());
                        state.startup = Some(startup);
                        Poll::Pending
                    }
                    Poll::Ready(result) => Poll::Ready(Some(result)),
                }
            })
            .await;
            if let (Some(mount), Some(result)) = (weak.upgrade(), result) {
                mount.borrow_mut().waiter = None;
                match result {
                    Ok(view) => mount.borrow_mut().running = Some(view),
                    Err(e) => on_error(e),
                }
            }
        });
        Self(mount)
    }

    /// Draws a frame soon, because something the app shows has changed. Does
    /// nothing until the view has started.
    pub fn invalidate(&self) -> Result<(), Error> {
        if let Some(view) = &self.0.borrow().running {
            view.invalidate()?;
        }
        Ok(())
    }

    /// The last frame, as a PNG data URL.
    pub fn capture(&self) -> Result<String, Error> {
        self.0
            .borrow()
            .running
            .as_ref()
            .ok_or_else(|| Error::Browser("view is not ready".into()))?
            .capture()
    }
}
