use super::{input::Input, window, Canvas, Css2DRenderer, Error, Options};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, ResizeObserver, Window};

struct Overlay {
    renderer: Css2DRenderer,
    element: HtmlElement,
}

impl Overlay {
    fn new(canvas: &Canvas) -> Result<Self, Error> {
        let renderer = Css2DRenderer::with_dom_element(None);
        let element = renderer
            .dom_element()
            .ok_or_else(|| Error::Browser("no label element".into()))?
            .clone();
        element
            .style()
            .set_css_text("position:absolute;inset:0;pointer-events:none;overflow:hidden");
        canvas
            .element
            .parent_element()
            .ok_or_else(|| Error::Browser("labels need a canvas parent".into()))?
            .append_child(&element)?;
        Ok(Self { renderer, element })
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.element.remove();
    }
}

pub(crate) struct State {
    window: Window,
    pub canvas: RefCell<Canvas>,
    options: Options,
    size: Cell<Option<(f64, f64, f64)>>,
    overlay: RefCell<Option<Overlay>>,
    pending: Cell<Option<i32>>,
    frame: Closure<dyn FnMut(f64)>,
    resize: Closure<dyn FnMut()>,
    observer: RefCell<Option<ResizeObserver>>,
    input: RefCell<Option<Input>>,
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

    pub fn invalidate(&self) {
        if let Err(e) = self.schedule() {
            (self.error)(e);
        }
    }

    fn draw(&self, timestamp: f64) -> Result<(), Error> {
        let mut canvas = self.canvas.borrow_mut();
        if canvas.host.0.lost.get() {
            return Ok(());
        }
        let width = f64::from(canvas.element.client_width());
        let height = f64::from(canvas.element.client_height());
        if width == 0.0 || height == 0.0 {
            return Ok(());
        }
        let ratio = self
            .options
            .pixel_ratio
            .unwrap_or_else(|| self.window.device_pixel_ratio());
        let size = Some((width, height, ratio));
        let mut overlay = self.overlay.borrow_mut();
        if self.size.get() != size {
            canvas.resize(width, height, ratio)?;
            if let Some(layer) = overlay.as_mut() {
                layer.renderer.set_size(width, height);
            }
            self.size.set(size);
        }
        let again = canvas.app.frame(timestamp);
        canvas.present()?;
        if let Some(layer) = overlay.as_mut() {
            canvas.app.labels(&mut layer.renderer);
        }
        if self.options.continuous || again {
            self.schedule()?;
        }
        Ok(())
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(id) = self.pending.take() {
            let _ = self.window.cancel_animation_frame(id);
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

/// A live view. Dropping it cancels the next frame and detaches all DOM bindings.
pub struct Running(Rc<State>);

impl Canvas {
    /// The application supplies CSS dimensions independent of the backing size.
    pub fn run(
        mut self,
        options: Options,
        error: impl Fn(Error) + 'static,
    ) -> Result<Running, Error> {
        let window = window()?;
        let overlay = options.labels.then(|| Overlay::new(&self)).transpose()?;
        let controls = self.app.controls().is_some();
        let element = self.element.clone();
        let state = Rc::new_cyclic(|weak: &Weak<State>| {
            let draw = weak.clone();
            let resize = weak.clone();
            State {
                window,
                canvas: RefCell::new(self),
                options,
                size: Cell::new(None),
                overlay: RefCell::new(overlay),
                pending: Cell::new(None),
                frame: Closure::new(move |timestamp: f64| {
                    if let Some(state) = draw.upgrade() {
                        state.pending.set(None);
                        if let Err(e) = state.draw(timestamp) {
                            (state.error)(e);
                        }
                    }
                }),
                resize: Closure::new(move || {
                    if let Some(state) = resize.upgrade() {
                        state.invalidate();
                    }
                }),
                observer: RefCell::new(None),
                input: RefCell::new(None),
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
                .replace(Some(Input::new(element, Rc::downgrade(&state))?));
        }
        state.schedule()?;
        Ok(Running(state))
    }
}

impl Running {
    pub fn invalidate(&self) -> Result<(), Error> {
        self.0.schedule()
    }
    pub fn capture(&self) -> Result<String, Error> {
        self.0
            .canvas
            .try_borrow_mut()
            .map_err(|_| Error::Browser("frame in progress".into()))?
            .capture()
    }
}
