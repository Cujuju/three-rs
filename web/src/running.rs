//! Frames, size and input for a canvas.

use super::{input::Input, window, Canvas, Error, Options};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{ResizeObserver, Window};

pub(crate) struct State {
    window: Window,
    pub canvas: RefCell<Canvas>,
    options: Options,
    /// CSS width and height, and the pixel ratio, of the last frame.
    size: Cell<Option<(f64, f64, f64)>>,
    pending: Cell<Option<i32>>,
    frame: Closure<dyn FnMut(f64)>,
    resize: Closure<dyn FnMut()>,
    observer: RefCell<Option<ResizeObserver>>,
    /// The query that fires when the pixel ratio stops being the one given.
    resolution: RefCell<Option<(f64, web_sys::MediaQueryList)>>,
    input: RefCell<Option<Input>>,
    last_error: RefCell<Option<Error>>,
    error: Box<dyn Fn(Error)>,
}

impl State {
    fn schedule(&self) -> Result<(), Error> {
        if self.pending.get().is_none() {
            let id = self
                .window
                .request_animation_frame(self.frame.as_ref().unchecked_ref())?;
            self.pending.set(Some(id));
        }
        Ok(())
    }

    /// A continuous view retries every frame, so an error is reported once
    /// until a frame succeeds.
    fn report(&self, error: Error) {
        if self.last_error.borrow().as_ref() != Some(&error) {
            self.last_error.replace(Some(error.clone()));
            (self.error)(error);
        }
    }

    pub fn invalidate(&self) {
        if let Err(e) = self.schedule() {
            self.report(e);
        }
    }

    fn ratio(&self) -> Result<f64, Error> {
        let ratio = if let Some(fixed) = self.options.pixel_ratio {
            fixed
        } else {
            let ratio = self.window.device_pixel_ratio();
            let mut watch = self.resolution.borrow_mut();
            if watch.as_ref().is_none_or(|(old, _)| *old != ratio) {
                let callback = self.resize.as_ref().unchecked_ref();
                if let Some((_, query)) = watch.take() {
                    query.remove_event_listener_with_callback("change", callback)?;
                }
                if let Some(query) = self
                    .window
                    .match_media(&format!("(resolution: {ratio}dppx)"))?
                {
                    query.add_event_listener_with_callback("change", callback)?;
                    *watch = Some((ratio, query));
                }
            }
            ratio
        };
        let cap = self.options.max_pixel_ratio.unwrap_or(f64::INFINITY);
        if !ratio.is_finite() || ratio <= 0.0 || cap.is_nan() || cap <= 0.0 {
            return Err(Error::Browser("invalid pixel ratio".into()));
        }
        Ok(ratio.min(cap))
    }

    fn draw(&self, timestamp: f64) -> Result<(), Error> {
        let mut canvas = self.canvas.borrow_mut();
        if canvas.host.0.lost.get() {
            return Ok(());
        }
        let width = f64::from(canvas.element.client_width());
        let height = f64::from(canvas.element.client_height());
        let ratio = self.ratio()?;
        if width.min(height) * ratio < 1.0 {
            return Ok(());
        }
        let size = Some((width, height, ratio));
        if self.size.get() != size {
            canvas.resize(width, height, ratio)?;
            self.size.set(size);
        }
        let again = canvas.app.frame(timestamp);
        canvas.present()?;
        if self.options.continuous || again {
            self.schedule()?;
        }
        self.last_error.take();
        Ok(())
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(id) = self.pending.take() {
            let _ = self.window.cancel_animation_frame(id);
        }
        if let Some((_, query)) = self.resolution.take() {
            let _ = query.remove_event_listener_with_callback(
                "change",
                self.resize.as_ref().unchecked_ref(),
            );
        }
        if let Some(observer) = self.observer.take() {
            observer.disconnect();
        }
        let _ = self
            .window
            .remove_event_listener_with_callback("resize", self.resize.as_ref().unchecked_ref());
        self.input.take();
    }
}

/// A view that is drawing. Dropping it cancels the next frame, removes every
/// listener and gives the canvas back.
pub struct Running(Rc<State>);

impl Canvas {
    /// Starts drawing and listening. `error` gets what goes wrong in a frame;
    /// the same error again is not repeated until a frame succeeds.
    ///
    /// Size the canvas with CSS. One whose layout comes from its `width` and
    /// `height` attributes keeps the size it has now.
    pub fn run(
        mut self,
        options: Options,
        error: impl Fn(Error) + 'static,
    ) -> Result<Running, Error> {
        let window = window()?;
        let mut controls = false;
        self.app.with_controls(&mut |_, _| controls = true);
        let keys = options.keys;
        let element = self.element.clone();
        let state = Rc::new_cyclic(|weak: &Weak<State>| {
            let draw = weak.clone();
            let resize = weak.clone();
            State {
                window,
                canvas: RefCell::new(self),
                options,
                size: Cell::new(None),
                pending: Cell::new(None),
                frame: Closure::new(move |timestamp: f64| {
                    if let Some(state) = draw.upgrade() {
                        state.pending.set(None);
                        if let Err(e) = state.draw(timestamp) {
                            if state.options.continuous && !state.canvas.borrow().host.0.lost.get()
                            {
                                state.invalidate();
                            }
                            state.report(e);
                        }
                    }
                }),
                resize: Closure::new(move || {
                    if let Some(state) = resize.upgrade() {
                        state.invalidate();
                    }
                }),
                observer: RefCell::new(None),
                resolution: RefCell::new(None),
                input: RefCell::new(None),
                last_error: RefCell::new(None),
                error: Box::new(error),
            }
        });
        let callback = state.resize.as_ref().unchecked_ref();
        let observer = ResizeObserver::new(callback)?;
        observer.observe(&element);
        state.observer.replace(Some(observer));
        state
            .window
            .add_event_listener_with_callback("resize", callback)?;
        if controls {
            state
                .input
                .replace(Some(Input::new(element, Rc::downgrade(&state), keys)?));
        }
        state.schedule()?;
        Ok(Running(state))
    }
}

impl Running {
    /// Draws a frame soon, because something the app shows has changed.
    pub fn invalidate(&self) -> Result<(), Error> {
        self.0.schedule()
    }

    /// The last frame, as a PNG data URL.
    pub fn capture(&self) -> Result<String, Error> {
        self.0
            .canvas
            .try_borrow_mut()
            .map_err(|_| Error::Browser("frame in progress".into()))?
            .capture()
    }
}
