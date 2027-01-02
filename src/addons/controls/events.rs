//! What the controls dispatch, and the cursor they set.

/// An event of three's `EventDispatcher`, which the controls that move a
/// camera dispatch. Read them in order with
/// [`OrbitControls::take_events`](super::OrbitControls::take_events),
/// [`TrackballControls::take_events`](super::TrackballControls::take_events) or
/// [`ArcballControls::take_events`](super::ArcballControls::take_events).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsEvent {
    /// `'start'`: an interaction began.
    Start,
    /// `'change'`: the camera or the target moved.
    Change,
    /// `'end'`: an interaction ended.
    End,
}

impl ControlsEvent {
    /// The JS event's `type`.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Change => "change",
            Self::End => "end",
        }
    }
}

/// `domElement.style.cursor`, for the host to apply to its window or element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CursorIcon {
    /// `''`: the element's own.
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
    pub fn as_css(self) -> &'static str {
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

/// Dispatched events, oldest first, bounded for a host that never takes them:
/// one still queued when an `update()` returned is dropped as the next begins.
#[derive(Debug, Default)]
pub(super) struct EventQueue {
    events: Vec<ControlsEvent>,
    /// How many of `events` were queued when the last `update()` returned.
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

    pub fn begin_update(&mut self) {
        self.events.drain(..self.stale);
    }

    pub fn end_update(&mut self) {
        self.stale = self.events.len();
    }
}
