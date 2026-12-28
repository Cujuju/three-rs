//! Port of `three.js/src/extras/Controls.js`, and the pieces the ported
//! controls share.

use super::OrbitCamera;

/// `Controls`: what every ported controls class has in common, as an
/// object-safe trait, so a host can hold a `Box<dyn Controls>` and swap one
/// for another.
///
/// Three's abstract base class also carries `object`, `domElement`, `state`,
/// `keys`, `mouseButtons` and `touches`. The first two are the host's (see
/// `docs/controls.md`); the rest have a different type in every class and are
/// fields or methods of the concrete types.
///
/// # Connecting
///
/// `connect( element )` registers DOM listeners in the JS. Here it takes the
/// element's size and turns the input methods on, and
/// [`disconnect`](Self::disconnect) turns them off: until the next `connect`
/// they do nothing, as if the listeners were gone. A new controls value is
/// connected, as one constructed with an element is.
pub trait Controls {
    /// `controls.enabled`: whether the controls respond to user input.
    fn enabled(&self) -> bool;

    /// Sets `controls.enabled`.
    fn set_enabled(&mut self, enabled: bool);

    /// Whether the input methods are on: `true` from construction or
    /// [`connect`](Self::connect) until [`disconnect`](Self::disconnect).
    fn is_connected(&self) -> bool;

    /// `connect( element )`: [`disconnect`](Self::disconnect), as three's
    /// base class does first, then take input again, for an element of this
    /// size.
    fn connect(&mut self, width: f64, height: f64);

    /// `disconnect()`: stop taking input, and drop whatever state the class
    /// drops with its listeners.
    fn disconnect(&mut self);

    /// `dispose()`: free what the controls hold. The base class's does
    /// nothing.
    fn dispose(&mut self) {}

    /// `update( delta )`, `delta` in seconds: one simulation step on
    /// `camera`. The base class's does nothing, and neither do the classes
    /// that work entirely in their input handlers.
    fn update(&mut self, camera: &mut dyn OrbitCamera, delta: f64) {
        let _ = (camera, delta);
    }
}

/// The events three's camera controls dispatch through `EventDispatcher`.
///
/// The set is closed; read queued events in dispatch order with
/// [`OrbitControls::take_events`](super::OrbitControls::take_events) and its
/// siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsEvent {
    /// `'start'`: an interaction began.
    Start,
    /// `'change'`: the controls moved the camera or their target.
    Change,
    /// `'end'`: an interaction ended.
    End,
}

impl ControlsEvent {
    /// The JS event's `type` (`"start"`, `"change"` or `"end"`).
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Change => "change",
            Self::End => "end",
        }
    }
}

/// `domElement.style.cursor`, as the controls set it. The host applies it to
/// its window or element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorIcon {
    /// `''`: no cursor set.
    #[default]
    Unset,
    /// `'auto'`.
    Auto,
    /// `'grab'`.
    Grab,
    /// `'grabbing'`.
    Grabbing,
    /// `'move'`.
    Move,
    /// `'pointer'`.
    Pointer,
}

impl CursorIcon {
    /// The CSS `cursor` value.
    pub fn as_css(&self) -> &'static str {
        match self {
            Self::Unset => "",
            Self::Auto => "auto",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::Move => "move",
            Self::Pointer => "pointer",
        }
    }
}

/// Dispatched events, oldest first, bounded for a host that never drains
/// them: one still queued when an `update()` returned is dropped as the next
/// `update()` begins.
#[derive(Debug, Default)]
pub(super) struct EventQueue {
    events: Vec<ControlsEvent>,
    /// The prefix of `events` queued when the last `update()` returned.
    stale: usize,
}

impl EventQueue {
    pub fn push(&mut self, event: ControlsEvent) {
        self.events.push(event);
    }

    pub fn take(&mut self) -> Vec<ControlsEvent> {
        self.stale = 0;
        std::mem::take(&mut self.events)
    }

    /// A public `update()` begins.
    pub fn begin_update(&mut self) {
        self.events.drain(..self.stale);
    }

    /// A public `update()` returns.
    pub fn end_update(&mut self) {
        self.stale = self.events.len();
    }
}
