//! Advanced actions: controls few people need, which show only while Shift is held, so the
//! everyday chrome stays quiet.

use gpui::{App, Global, ModifiersChangedEvent, Window};

/// Whether Shift was held at the last change of the modifier keys. The root view keeps it with
/// [`Advanced::follow`], and a view that shows advanced actions observes it to redraw as Shift
/// goes down and up.
#[derive(Default)]
pub struct Advanced(bool);

impl Global for Advanced {}

impl Advanced {
    /// Whether advanced actions show now, which is while Shift is held in `window`.
    pub fn shown(window: &Window) -> bool {
        window.modifiers().shift
    }

    /// Follows a change of the modifier keys, from the root view, which every such change
    /// passes through whatever has the focus.
    pub fn follow(event: &ModifiersChangedEvent, cx: &mut App) {
        let held = event.modifiers.shift;
        if cx.try_global::<Self>().map(|advanced| advanced.0) != Some(held) {
            cx.set_global(Self(held));
        }
    }
}
