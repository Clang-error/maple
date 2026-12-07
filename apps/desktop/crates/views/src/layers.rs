//! The order the window's layers opened in, so Escape closes the one on top. Whether a layer is
//! open is not kept here: the root asks each layer's own state, and this list only ranks the
//! open ones, so a layer closed some other way can never be left behind in it.

use gpui::{App, Global};

/// A part of the window that covers what is under it and that Escape closes. Menus, modals and
/// focused fields are not layers: they answer Escape themselves before it reaches the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Settings,
    Expanded,
    Fullscreen,
    Video,
}

/// The layers in the order they last opened, the newest last.
#[derive(Default)]
struct Opened(Vec<Layer>);

impl Global for Opened {}

/// Puts `layer` on top. Call it when the layer opens; closing needs no call.
pub(crate) fn raise(layer: Layer, cx: &mut App) {
    let opened = &mut cx.default_global::<Opened>().0;
    opened.retain(|other| *other != layer);
    opened.push(layer);
}

/// The layer Escape closes out of the `open` ones: the one opened last. A layer whose opening
/// was never seen ranks below every raised one, and `open` lists those lowest first.
pub(crate) fn topmost(open: impl IntoIterator<Item = Layer>, cx: &App) -> Option<Layer> {
    let opened = cx
        .try_global::<Opened>()
        .map_or(&[][..], |opened| &opened.0);
    rank(open, opened)
}

fn rank(open: impl IntoIterator<Item = Layer>, opened: &[Layer]) -> Option<Layer> {
    // max_by_key keeps the last of equal keys, so unraised layers fall back to `open`'s order
    open.into_iter().max_by_key(|layer| {
        opened
            .iter()
            .position(|other| other == layer)
            .map_or(0, |at| at + 1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layer_opened_last_closes_first() {
        let opened = [Layer::Expanded, Layer::Fullscreen];
        let open = [Layer::Expanded, Layer::Fullscreen];
        assert_eq!(rank(open, &opened), Some(Layer::Fullscreen));
        let opened = [Layer::Fullscreen, Layer::Expanded];
        assert_eq!(rank(open, &opened), Some(Layer::Expanded));
    }

    #[test]
    fn a_closed_layer_is_skipped_even_when_it_opened_last() {
        let opened = [Layer::Settings, Layer::Video];
        assert_eq!(rank([Layer::Settings], &opened), Some(Layer::Settings));
        assert_eq!(rank([], &opened), None);
    }

    #[test]
    fn unraised_layers_follow_the_given_order_below_raised_ones() {
        let open = [Layer::Settings, Layer::Expanded, Layer::Fullscreen];
        assert_eq!(rank(open, &[]), Some(Layer::Fullscreen));
        assert_eq!(rank(open, &[Layer::Settings]), Some(Layer::Settings));
    }
}
