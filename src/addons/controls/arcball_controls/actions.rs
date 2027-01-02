//! `mouseActions`: which operation each button, wheel and modifier starts.

use super::{ArcballControls, State};
use crate::addons::controls::MouseButton;

/// What a mouse action does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcballOperation {
    /// `'PAN'`.
    Pan,
    /// `'ROTATE'`.
    Rotate,
    /// `'ZOOM'`: dolly a perspective camera, zoom an orthographic one.
    Zoom,
    /// `'FOV'`: change a perspective camera's field of view while dollying,
    /// so the target keeps its size (the "vertigo" effect).
    Fov,
}

impl ArcballOperation {
    pub(super) fn state(self) -> State {
        match self {
            Self::Pan => State::Pan,
            Self::Rotate => State::Rotate,
            Self::Zoom => State::Scale,
            Self::Fov => State::Fov,
        }
    }
}

/// What starts a mouse action: `0`, `1`, `2` or `'WHEEL'`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcballInput {
    /// A mouse button.
    Button(MouseButton),
    /// The wheel.
    Wheel,
}

/// The modifier key of a mouse action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArcballKey {
    /// `'CTRL'`: Control, or Command.
    Ctrl,
    /// `'SHIFT'`.
    Shift,
}

impl ArcballKey {
    pub(super) fn held(ctrl: bool, meta: bool, shift: bool) -> Option<Self> {
        if ctrl || meta {
            Some(Self::Ctrl)
        } else {
            shift.then_some(Self::Shift)
        }
    }
}

/// One entry of [`ArcballControls::mouse_actions`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArcballMouseAction {
    /// What it does.
    pub operation: ArcballOperation,
    /// The button, or the wheel.
    pub input: ArcballInput,
    /// The modifier it needs. An action without one also answers to a
    /// modifier no other action of the same input claims.
    pub key: Option<ArcballKey>,
}

/// `initializeMouseActions()`.
pub(super) fn default_mouse_actions() -> Vec<ArcballMouseAction> {
    use ArcballInput::{Button, Wheel};
    use ArcballKey::{Ctrl, Shift};
    use ArcballOperation::{Fov, Pan, Rotate, Zoom};

    [
        (Pan, Button(MouseButton::Left), Some(Ctrl)),
        (Pan, Button(MouseButton::Right), None),
        (Rotate, Button(MouseButton::Left), None),
        (Zoom, Wheel, None),
        (Zoom, Button(MouseButton::Middle), None),
        (Fov, Wheel, Some(Shift)),
        (Fov, Button(MouseButton::Middle), Some(Shift)),
    ]
    .map(|(operation, input, key)| ArcballMouseAction {
        operation,
        input,
        key,
    })
    .to_vec()
}

impl ArcballControls {
    /// `controls.mouseActions`. A host that shows a context menu should not
    /// while the right button is among them.
    pub fn mouse_actions(&self) -> &[ArcballMouseAction] {
        &self.mouse_actions
    }

    /// `setMouseAction( operation, mouse, key )`: binds `operation`, replacing
    /// the action already on that input and key. Returns `false`, and binds
    /// nothing, for [`MouseButton::Other`] and for a pan or rotation on the
    /// wheel.
    pub fn set_mouse_action(
        &mut self,
        operation: ArcballOperation,
        input: ArcballInput,
        key: Option<ArcballKey>,
    ) -> bool {
        let possible = match input {
            ArcballInput::Button(button) => button != MouseButton::Other,
            ArcballInput::Wheel => {
                matches!(operation, ArcballOperation::Zoom | ArcballOperation::Fov)
            }
        };
        if !possible {
            return false;
        }

        let action = ArcballMouseAction {
            operation,
            input,
            key,
        };
        match self.position_of(input, key) {
            Some(index) => self.mouse_actions[index] = action,
            None => self.mouse_actions.push(action),
        }
        true
    }

    /// `unsetMouseAction( mouse, key )`: removes the action on that input and
    /// key. Returns whether there was one.
    pub fn unset_mouse_action(&mut self, input: ArcballInput, key: Option<ArcballKey>) -> bool {
        let found = self.position_of(input, key);
        if let Some(index) = found {
            self.mouse_actions.remove(index);
        }
        found.is_some()
    }

    fn position_of(&self, input: ArcballInput, key: Option<ArcballKey>) -> Option<usize> {
        let mut actions = self.mouse_actions.iter();
        actions.position(|a| a.input == input && a.key == key)
    }

    /// `getOpFromAction( mouse, key )`: falls back to the action without a
    /// key.
    pub(super) fn operation_for(
        &self,
        input: ArcballInput,
        key: Option<ArcballKey>,
    ) -> Option<ArcballOperation> {
        let index = self
            .position_of(input, key)
            .or_else(|| self.position_of(input, None))?;
        Some(self.mouse_actions[index].operation)
    }
}
