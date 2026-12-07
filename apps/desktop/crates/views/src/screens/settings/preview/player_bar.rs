//! The Player bar page's preview: the real player bar over the cover's wash, laid out for the
//! width of the preview and blocked from the pointer, so it follows the player style, layout,
//! seek style, transparency and time-left settings without starting anything.

use std::cell::OnceCell;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Window, div};
use state::Maple;
use ui::{ActiveTheme as _, Room};

use crate::chrome::PlayerBar;
use crate::screens::settings::{Layout, SettingsView};

/// What the Player bar page's preview keeps between frames: the bar it draws, built the first
/// time the page shows.
#[derive(Default)]
pub(in crate::screens::settings) struct PlayerBarPreview {
    bar: OnceCell<Entity<PlayerBar>>,
}

/// The Player bar page's preview. The bar draws what is loaded, and a bar with nothing loaded
/// draws its idle controls; the wash behind it follows the track playing, or the one picked from
/// history.
pub(in crate::screens::settings) fn preview(
    state: &PlayerBarPreview,
    view: &SettingsView,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Option<AnyElement> {
    let width = Layout::of(window, cx).width;
    let bar = state
        .bar
        .get_or_init(|| {
            let maple = Maple::global(cx);
            let (playback, queue) = (maple.playback.clone(), maple.queue.clone());
            cx.new(|cx| PlayerBar::new(playback, queue, cx))
        })
        .clone();
    bar.update(cx, |bar, cx| bar.set_span(width, cx));
    let height = PlayerBar::height_in(Room::of(width), window, cx);
    let sample = view.previews.playing_or_picked(cx);
    let field = view.previews.ambient(sample.large_cover(cx), cx);
    let theme = *cx.theme();

    Some(
        super::framed(
            div()
                .relative()
                .w_full()
                // the wash shows over the room above the bar, as it does over the page
                .h(height + theme.metrics.inset * 2.)
                .overflow_hidden()
                .bg(theme.background)
                .child(field)
                .child(div().absolute().left_0().right_0().bottom_0().child(bar))
                // a preview must not start playback or open a menu
                .child(div().absolute().inset_0().block_mouse_except_scroll()),
            cx,
        )
        .into_any_element(),
    )
}
