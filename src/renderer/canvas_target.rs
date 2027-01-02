//! Port of `three.js/src/renderers/common/CanvasTarget.js`: the canvas a
//! renderer draws into, with the size, viewport and scissor that go with it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::{RenderTarget, Renderer, FULL_DEPTH_RANGE};
use crate::math::Vector4;

/// The size of an HTML `<canvas>` nobody has sized.
const DEFAULT_SIZE: (f64, f64) = (300.0, 150.0);

/// `new CanvasTarget( domElement )` — one canvas and its state. A renderer
/// starts with its own; [`Renderer::set_canvas_target`] switches it to
/// another, so one renderer can fill several canvases.
///
/// Cloning is a handle copy. Sizes, viewport and scissor are in logical
/// pixels, measured from the top left. Dropping the last handle is
/// `canvasTarget.dispose()`.
#[derive(Clone)]
pub struct CanvasTarget(Rc<RefCell<State>>);

pub(super) struct State {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) pixel_ratio: f64,
    pub(super) viewport: Vector4,
    /// `viewport.minDepth` and `viewport.maxDepth`.
    pub(super) viewport_depth: [f32; 2],
    pub(super) scissor: Vector4,
    pub(super) scissor_test: bool,
    /// The host's texture to draw into, in place of one the renderer makes.
    pub(super) texture: Option<wgpu::Texture>,
    /// Counts the `resize` events, each of which clears a canvas.
    pub(super) resizes: u32,
}

impl std::fmt::Debug for CanvasTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.0.borrow();
        f.debug_struct("CanvasTarget")
            .field("width", &state.width)
            .field("height", &state.height)
            .field("pixel_ratio", &state.pixel_ratio)
            .finish_non_exhaustive()
    }
}

/// Two handles are equal when they are one canvas target.
impl PartialEq for CanvasTarget {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for CanvasTarget {}

impl Default for CanvasTarget {
    fn default() -> Self {
        Self::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1)
    }
}

impl CanvasTarget {
    /// A canvas of `width` × `height` logical pixels at a pixel ratio of 1.
    pub fn new(width: f64, height: f64) -> Self {
        let whole = Vector4::new(0.0, 0.0, width, height);
        Self(Rc::new(RefCell::new(State {
            width,
            height,
            pixel_ratio: 1.0,
            viewport: whole,
            viewport_depth: FULL_DEPTH_RANGE,
            scissor: whole,
            scissor_test: false,
            texture: None,
            resizes: 0,
        })))
    }

    pub(super) fn state(&self) -> std::cell::Ref<'_, State> {
        self.0.borrow()
    }

    /// `canvasTarget.getSize( target )`, in logical pixels.
    pub fn size(&self) -> (f64, f64) {
        let state = self.0.borrow();
        (state.width, state.height)
    }

    /// `canvasTarget.setSize( width, height )`: also resets the viewport, but
    /// not the scissor, and clears the canvas.
    pub fn set_size(&self, width: f64, height: f64) {
        let pixel_ratio = self.pixel_ratio();
        self.set_drawing_buffer_size(width, height, pixel_ratio);
    }

    /// `canvasTarget.getPixelRatio()`.
    pub fn pixel_ratio(&self) -> f64 {
        self.0.borrow().pixel_ratio
    }

    /// `canvasTarget.setPixelRatio( value )`: a new ratio is a
    /// [`set_size`](Self::set_size), and the current one does nothing.
    pub fn set_pixel_ratio(&self, pixel_ratio: f64) {
        if self.pixel_ratio() != pixel_ratio {
            let (width, height) = self.size();
            self.set_drawing_buffer_size(width, height, pixel_ratio);
        }
    }

    /// `canvasTarget.getDrawingBufferSize( target )`, in physical pixels.
    pub fn drawing_buffer_size(&self) -> (u32, u32) {
        let state = self.0.borrow();
        (
            (state.width * state.pixel_ratio).floor() as u32,
            (state.height * state.pixel_ratio).floor() as u32,
        )
    }

    /// `canvasTarget.setDrawingBufferSize( width, height, pixelRatio )`:
    /// [`set_size`](Self::set_size) and the pixel ratio at once.
    pub fn set_drawing_buffer_size(&self, width: f64, height: f64, pixel_ratio: f64) {
        {
            let mut state = self.0.borrow_mut();
            state.width = width;
            state.height = height;
            state.pixel_ratio = pixel_ratio;
            state.resizes = state.resizes.wrapping_add(1);
        }
        self.set_viewport(0.0, 0.0, width, height);
    }

    /// `canvasTarget.getViewport( target )`.
    pub fn viewport(&self) -> Vector4 {
        self.0.borrow().viewport
    }

    /// `canvasTarget.setViewport( x, y, width, height )`, over the depth range
    /// 0 to 1.
    pub fn set_viewport(&self, x: f64, y: f64, width: f64, height: f64) {
        let [min_depth, max_depth] = FULL_DEPTH_RANGE;
        self.set_viewport_with_depth(x, y, width, height, min_depth, max_depth);
    }

    /// `canvasTarget.setViewport( x, y, width, height, minDepth, maxDepth )`.
    /// As in three.js, the depth range only applies to a render that draws
    /// straight to the canvas, without the output pass, and to a rectangle
    /// smaller than the canvas. Otherwise it is 0 to 1.
    pub fn set_viewport_with_depth(
        &self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        min_depth: f32,
        max_depth: f32,
    ) {
        let mut state = self.0.borrow_mut();
        state.viewport = Vector4::new(x, y, width, height);
        state.viewport_depth = [min_depth, max_depth];
    }

    /// `canvasTarget.getScissor( target )`.
    pub fn scissor(&self) -> Vector4 {
        self.0.borrow().scissor
    }

    /// `canvasTarget.setScissor( x, y, width, height )`, which applies while
    /// [`set_scissor_test`](Self::set_scissor_test) is on.
    pub fn set_scissor(&self, x: f64, y: f64, width: f64, height: f64) {
        self.0.borrow_mut().scissor = Vector4::new(x, y, width, height);
    }

    /// `canvasTarget.getScissorTest()`.
    pub fn scissor_test(&self) -> bool {
        self.0.borrow().scissor_test
    }

    /// `canvasTarget.setScissorTest( boolean )`.
    pub fn set_scissor_test(&self, scissor_test: bool) {
        self.0.borrow_mut().scissor_test = scissor_test;
    }

    /// `canvasTarget.domElement`: the host's texture this canvas draws into,
    /// or `None` for one the renderer makes. See
    /// [`Renderer::set_canvas_texture`] for what it has to be.
    pub fn set_texture(&self, texture: Option<wgpu::Texture>) {
        self.0.borrow_mut().texture = texture;
    }

    /// `canvasTarget.dispose()` — drops this handle. The renderer frees what
    /// it keeps for the canvas at a later render, once every handle is gone.
    pub fn dispose(self) {}
}

/// The stand-in for the renderer's canvas / default framebuffer: a colour
/// texture at drawing-buffer size, plus the MSAA texture the `antialias` option
/// asks for.
pub(super) struct CanvasFramebuffer {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) sample_count: u32,
    /// [`State::resizes`] when this was made.
    pub(super) resizes: u32,
    /// [`State::texture`] when `color` was set.
    pub(super) host: Option<wgpu::Texture>,
    /// `None` between a change of host texture and the next `prepare_canvas`,
    /// so swapping drops the previous texture while keeping MSAA/depth.
    pub(super) color: Option<wgpu::Texture>,
    pub(super) msaa: Option<wgpu::Texture>,
    /// `Renderer.depth` is `true` by default, so a canvas pass gets a depth
    /// buffer, in `depth_buffer_format`.
    pub(super) depth: Option<wgpu::Texture>,
}

impl CanvasFramebuffer {
    /// The colour texture, which a pass has once its canvas is prepared.
    pub(super) fn color(&self) -> &wgpu::Texture {
        self.color
            .as_ref()
            .expect("three-rs: prepare_canvas() sets the canvas colour texture")
    }
}

/// What the renderer keeps for a canvas target that is not the current one:
/// its contents and its `Renderer._frameBufferTargets` entry.
pub(super) struct ParkedCanvas {
    target: Weak<RefCell<State>>,
    canvas: Option<CanvasFramebuffer>,
    frame_buffer_target: Option<RenderTarget>,
}

impl Renderer {
    /// `renderer.setCanvasTarget( canvasTarget )`: draw into another canvas.
    /// The renderer's size, pixel ratio, viewport and scissor are the canvas
    /// target's, so they change with it, and
    /// [`read_canvas_pixels`](Self::read_canvas_pixels) and
    /// [`present`](Self::present) take the new one. The previous canvas keeps
    /// its contents.
    pub fn set_canvas_target(&mut self, canvas_target: &CanvasTarget) {
        if self.canvas_target == *canvas_target {
            return;
        }
        self.sweep_parked_canvases();
        let key = Rc::as_ptr(&canvas_target.0);
        let next = self
            .parked_canvases
            .iter()
            .position(|parked| parked.target.as_ptr() == key)
            .map(|at| self.parked_canvases.swap_remove(at));
        let (canvas, frame_buffer_target) = next.map_or((None, None), |parked| {
            (parked.canvas, parked.frame_buffer_target)
        });
        let previous = std::mem::replace(&mut self.canvas_target, canvas_target.clone());
        self.parked_canvases.push(ParkedCanvas {
            target: Rc::downgrade(&previous.0),
            canvas: std::mem::replace(&mut self.canvas, canvas),
            frame_buffer_target: std::mem::replace(
                &mut self.frame_buffer_target,
                frame_buffer_target,
            ),
        });
    }

    /// `renderer.getCanvasTarget()`.
    pub fn canvas_target(&self) -> CanvasTarget {
        self.canvas_target.clone()
    }

    /// Free what is kept for canvas targets with no handle left.
    pub(super) fn sweep_parked_canvases(&mut self) {
        self.parked_canvases
            .retain(|parked| parked.target.strong_count() > 0);
    }

    /// `_onCanvasTargetResize()`: drop the canvas textures that a change to
    /// the current canvas target, made through any handle, has outdated.
    pub(super) fn sync_canvas(&mut self) {
        let state = self.canvas_target.0.borrow();
        if self
            .canvas
            .as_ref()
            .is_some_and(|canvas| canvas.resizes != state.resizes)
        {
            self.canvas = None;
        }
        if let Some(canvas) = &mut self.canvas {
            if canvas.host != state.texture {
                canvas.host = state.texture.clone();
                canvas.color = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resize_resets_the_viewport_and_keeps_the_scissor() {
        let target = CanvasTarget::new(40.0, 20.0);
        target.set_viewport_with_depth(1.0, 2.0, 3.0, 4.0, 0.25, 0.5);
        target.set_scissor(5.0, 6.0, 7.0, 8.0);

        target.set_pixel_ratio(1.0);
        assert_eq!(target.viewport(), Vector4::new(1.0, 2.0, 3.0, 4.0));

        target.set_pixel_ratio(1.5);
        assert_eq!(target.viewport(), Vector4::new(0.0, 0.0, 40.0, 20.0));
        assert_eq!(target.state().viewport_depth, [0.0, 1.0]);
        assert_eq!(target.scissor(), Vector4::new(5.0, 6.0, 7.0, 8.0));
        assert_eq!(target.drawing_buffer_size(), (60, 30));

        target.set_size(11.0, 7.0);
        assert_eq!(target.drawing_buffer_size(), (16, 10));
        assert_eq!(target.state().resizes, 2);
    }
}
