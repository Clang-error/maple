//! The YouTube Music bar: the song on the left, transport with a round play button in the
//! centre followed, after a gap, by the thumbs as a connected pair, the time, volume and the
//! player chevron on the right, and the seek line along the top edge. Shuffle, repeat and the
//! thumbs leave together below `Room::Roomy`. Clicking the bar anywhere the controls leave bare opens the expanded player and
//! right-clicking it opens the track menu.

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, App, ClickEvent, Context, Div, MouseButton, MouseDownEvent,
    Stateful, Window, div, px,
};
use i18n::t;
use input::ShowMembers;
use router::{Destination, SettingsPage, navigate};
use state::{Maple, PlayerStyle, YouTubeBarLayout};
use ui::{
    ActiveTheme as _, Button, Connected, Menu, MenuItem, Motion, Popup, Room, ease_out_cubic,
};

use super::{PlayerBar, VOLUME_WIDTH, Volume};
use crate::chrome::expanded::ExpandedTab;
use crate::chrome::{Chrome, Expanded};
use crate::shared::transport::{next, previous, repeat, shuffle, toggle};

/// The width of the bar's top border, transparent here, which the seek line lies over.
const BORDER: gpui::Pixels = px(1.);

/// How many controls tall the round play button is, and the share of the foreground it lifts to.
const PLAY_SCALE: f32 = 1.3;
const PLAY_HOVER: f32 = 0.85;
/// The Material FAB's corners while paused, and how much wider than tall it is.
const FAB_RADIUS: gpui::Pixels = px(16.);
const FAB_WIDTH: f32 = 1.15;
/// The corners of the floating bar and of the Material sheet's top edge.
pub(super) const ISLAND_RADIUS: gpui::Pixels = px(14.);
pub(super) const SHEET_RADIUS: gpui::Pixels = px(16.);
/// How far the floating bar keeps from the window's sides and bottom.
pub(super) const ISLAND_INSET: gpui::Pixels = px(12.);

impl PlayerBar {
    /// Fills `base`, the bar's surface, with the YouTube Music layout the listener chose.
    pub(super) fn youtube_bar(
        &mut self,
        base: Stateful<Div>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let room = Chrome::window_room(window);
        let layout = youtube_layout(cx);
        let open = Expanded::is_open(cx);
        let playback = self.playback.clone();
        let wide = room.fits(Room::Roomy);
        let song = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap_3()
            .child(self.artwork(window, cx))
            .when(room.fits(Room::Snug), |this| {
                this.child(guarded(self.track_details(false, true, cx)).flex_initial())
            });
        let rating = wide.then(|| self.rating(cx));
        let play = self.play_button(layout, cx);
        let clock = wide.then(|| self.clock.clone());
        let sound = room.fits(Room::Snug).then(|| {
            let volume = match room.fits(Room::Wide) {
                true => Volume::Slider(px(VOLUME_WIDTH)),
                false => Volume::Rising,
            };
            guarded(self.sound(volume, cx)).flex_none()
        });
        let more = self.more_button(cx);
        let expand = Button::new("player-expand")
            .ghost()
            .small()
            .icon(match open {
                true => "icons/chevron-down.svg",
                false => "icons/chevron-up.svg",
            })
            .tooltip_above(match open {
                true => "player-collapse",
                false => "player-expand",
            })
            .expanded(open)
            .on_click(|_, _, cx| Expanded::toggle(cx));
        let side = || div().flex().flex_1().min_w_0().items_center();
        let cluster = || div().flex().flex_none().items_center().gap_1();

        let (left, middle, right) = match layout {
            // Transport and time first, the song with its rating in the middle, the tools last.
            YouTubeBarLayout::Ytm2025 => (
                side()
                    .gap_1()
                    .child(previous(&playback, false, cx))
                    .child(play)
                    .child(next(&playback, false, cx))
                    .children(clock.map(|clock| div().ml_2().child(clock))),
                div()
                    .flex()
                    .flex_initial()
                    .min_w_0()
                    .items_center()
                    .child(song)
                    .children(rating.map(|rating| rating.ml_3())),
                side()
                    .justify_end()
                    .gap_2()
                    .children(sound)
                    .when(wide, |this| {
                        this.child(repeat(&playback, false, cx))
                            .child(shuffle(&playback, false, cx))
                    })
                    .child(more)
                    .child(expand),
            ),
            // The song keeps its rating; the transport joins into groups around the FAB.
            YouTubeBarLayout::Material => (
                side()
                    .gap_3()
                    .child(song)
                    .children(rating.map(|rating| rating.flex_none())),
                cluster()
                    .gap_2()
                    .child(group(
                        "transport-before",
                        wide.then(|| shuffle(&playback, false, cx)),
                        Some(previous(&playback, false, cx)),
                    ))
                    .child(play)
                    .child(group(
                        "transport-after",
                        Some(next(&playback, false, cx)),
                        wide.then(|| repeat(&playback, false, cx)),
                    )),
                side()
                    .justify_end()
                    .gap_2()
                    .children(clock)
                    .children(sound)
                    .child(more)
                    .child(expand),
            ),
            YouTubeBarLayout::Ytm2026 | YouTubeBarLayout::Floating => (
                side().gap_3().child(song),
                cluster()
                    .when(wide, |this| this.child(shuffle(&playback, false, cx)))
                    .child(previous(&playback, false, cx))
                    .child(play)
                    .child(next(&playback, false, cx))
                    .when(wide, |this| this.child(repeat(&playback, false, cx)))
                    .children(rating.map(|rating| rating.ml_3())),
                side()
                    .justify_end()
                    .gap_2()
                    .children(clock)
                    .children(sound)
                    .child(more)
                    .child(expand),
            ),
        };
        // The seek line keeps clear of a rounded bar's corners.
        let inset = match layout {
            YouTubeBarLayout::Floating => ISLAND_RADIUS,
            YouTubeBarLayout::Material => SHEET_RADIUS,
            _ => gpui::Pixels::ZERO,
        };

        base.items_center()
            .gap_4()
            .on_click(|_, _, cx| Expanded::toggle(cx))
            // Right-clicking the bare bar opens the track menu, as the cover and title do.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    this.open_playing_menu(event.position, cx);
                }),
            )
            .child(left)
            .child(middle)
            .child(right)
            .child(
                // The line is the bar's top edge, with no hairline under it, and its hit area below.
                guarded(self.edge.clone())
                    .absolute()
                    .top(-BORDER)
                    .left(inset)
                    .right(inset),
            )
    }

    /// The like and dislike pair, joined; dislike only where the provider takes it.
    fn rating(&self, cx: &Context<Self>) -> Div {
        let id = self
            .playback
            .read(cx)
            .shown_track(cx)
            .and_then(|track| track.id);
        let dislikes = id.as_deref().is_some_and(|id| {
            Maple::global(cx)
                .session
                .read(cx)
                .capabilities_of(state::Shelf::of(id))
                .dislike
        });
        let (up, liked) = self.thumbs_up(cx);
        let (down, disliked) = self.thumbs_down(cx);
        guarded(
            Connected::new("track-rating")
                .name(t!("player-rating"))
                .when(dislikes, |this| this.half(down, disliked))
                .half(up, liked),
        )
    }

    /// The play button: a circle in the cover's colour, or in the Material layout a FAB that is a
    /// rounded square while paused and rounds into a circle while it plays.
    fn play_button(&self, layout: YouTubeBarLayout, cx: &Context<Self>) -> gpui::AnyElement {
        let theme = *cx.theme();
        let big = theme.metrics.control * PLAY_SCALE;
        let playback = self.playback.read(cx);
        let tint = playback
            .shown_track(cx)
            .and_then(|track| track.cover)
            .and_then(|cover| ui::cover_palette(&cover, cx))
            .and_then(|palette| palette.primary)
            .unwrap_or(theme.foreground);
        // whichever of the theme's two inks stands further from the fill
        let ink = match (tint.l - theme.background.l).abs() > (tint.l - theme.foreground.l).abs() {
            true => theme.background,
            false => theme.foreground,
        };
        let button = toggle(&self.playback, true, false, cx)
            .fill(tint, tint.opacity(PLAY_HOVER))
            .tint(ink);
        if layout != YouTubeBarLayout::Material {
            return button.rounded_full().size(big).into_any_element();
        }
        let playing = playback.wants_playing();
        let (from, to) = match playing {
            true => (FAB_RADIUS, big / 2.),
            false => (big / 2., FAB_RADIUS),
        };
        let fab = button.h(big).w(big * FAB_WIDTH);
        match cx.reduce_motion() {
            true => fab.rounded(to).into_any_element(),
            false => fab
                .with_animation(
                    gpui::ElementId::NamedInteger("player-fab".into(), u64::from(playing)),
                    Animation::new(Motion::Base.span()).with_easing(ease_out_cubic),
                    move |fab, progress| fab.rounded(from + (to - from) * progress),
                )
                .into_any_element(),
        }
    }

    /// The ⋯ button at the end of the bar, which opens the menu of the player's other places.
    fn more_button(&self, cx: &Context<Self>) -> impl IntoElement {
        guarded(
            Button::new("player-more")
                .ghost()
                .small()
                .icon("icons/ellipsis-vertical.svg")
                .tooltip_above("player-more")
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    this.more = Some(event.position());
                    cx.notify();
                })),
        )
    }

    /// The ⋯ menu: the expanded player's tabs, listening together where it is on, the equalizer
    /// and the sound settings, where the output device is chosen.
    pub(super) fn more_menu(&self, cx: &Context<Self>) -> Option<Popup> {
        let position = self.more?;
        let lyrics = self.settings.read(cx).lyrics_enabled();
        let together =
            state::sessions_enabled() && Maple::global(cx).listening.read(cx).available(cx);
        let reveal = |tab: ExpandedTab, key: &'static str, icon: &'static str| {
            MenuItem::new(key, i18n::lookup(key, None))
                .icon(icon)
                .on_click(move |_, _, cx| Expanded::reveal(tab, cx))
        };
        let menu = Menu::new("player-more-menu")
            .item(reveal(
                ExpandedTab::UpNext,
                "player-tab-up-next",
                "icons/list-music.svg",
            ))
            .when(lyrics, |menu| {
                menu.item(reveal(
                    ExpandedTab::Lyrics,
                    "player-tab-lyrics",
                    "icons/mic-vocal.svg",
                ))
            })
            .item(reveal(
                ExpandedTab::Related,
                "player-tab-related",
                "icons/radio.svg",
            ))
            .item(MenuItem::separator("player-more-separator"))
            .when(together, |menu| {
                menu.item(
                    MenuItem::new("player-sessions", t!("player-sessions"))
                        .icon("icons/users-round-collaboration.svg")
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(ShowMembers), cx)
                        }),
                )
            })
            .item(
                MenuItem::new("settings-equalizer", t!("settings-equalizer"))
                    .icon("icons/sliders-horizontal.svg")
                    .on_click(|_, _, cx| navigate(Destination::Equalizer, cx)),
            )
            .item(
                MenuItem::new("player-sound-settings", t!("player-sound-settings"))
                    .icon("icons/speaker.svg")
                    .on_click(|_, _, cx| navigate(Destination::Settings(SettingsPage::Sound), cx)),
            );
        Some(
            Popup::new(position, menu).on_close(cx.listener(|this, _, _, cx| {
                this.more = None;
                cx.notify();
            })),
        )
    }

    /// The thumbs-up that likes the playing track, which in YouTube Music is what puts it in
    /// Liked songs, with whether it is liked. Liking a track takes a dislike back, since
    /// YouTube keeps one rating.
    fn thumbs_up(&self, cx: &Context<Self>) -> (Button, bool) {
        let playback = self.playback.clone();
        let library = Maple::global(cx).library.clone();
        let id = playback.read(cx).shown_track(cx).and_then(|track| track.id);
        let saved = id.as_deref().is_some_and(|id| library.read(cx).saved(id));

        let button = Button::new("toggle-liked-track")
            .ghost()
            .small()
            .icon(match saved {
                true => "icons/thumbs-up-filled.svg",
                false => "icons/thumbs-up.svg",
            })
            .tooltip_above(match saved {
                true => "player-unlike",
                false => "player-like",
            })
            .disabled(id.is_none())
            .on_click(move |_, _, cx| {
                let Some(track) = playback.read(cx).track().cloned() else {
                    return;
                };
                if let Some(id) = track.id.clone().filter(|id| playback.read(cx).disliked(id)) {
                    playback.update(cx, |playback, cx| playback.toggle_dislike(&id, cx));
                }
                library.update(cx, |library, cx| library.toggle(track, cx));
            });
        (button, saved)
    }

    /// The thumbs-down with whether the listener has disliked the playing track. Disliking a
    /// liked track drops the like first, since YouTube keeps one rating.
    fn thumbs_down(&self, cx: &Context<Self>) -> (Button, bool) {
        let playback = self.playback.clone();
        let library = Maple::global(cx).library.clone();
        let id = playback.read(cx).shown_track(cx).and_then(|track| track.id);
        let disliked = id
            .as_deref()
            .is_some_and(|id| playback.read(cx).disliked(id));

        let button = Button::new("toggle-disliked-track")
            .ghost()
            .small()
            .icon(match disliked {
                true => "icons/thumbs-down-filled.svg",
                false => "icons/thumbs-down.svg",
            })
            .tooltip_above(match disliked {
                true => "player-undislike",
                false => "player-dislike",
            })
            .disabled(id.is_none())
            .on_click(move |_, _, cx| {
                let Some(track) = playback.read(cx).track().cloned() else {
                    return;
                };
                let Some(id) = track.id.clone() else {
                    return;
                };
                let liked = library.read(cx).saved(&id);
                if liked && !playback.read(cx).disliked(&id) {
                    library.update(cx, |library, cx| library.toggle(track, cx));
                }
                playback.update(cx, |playback, cx| playback.toggle_dislike(&id, cx));
            });
        (button, disliked)
    }
}

/// Keeps a press on `part` from reaching the bar, so the controls and links in it keep their
/// own clicks and only the bare bar opens the player.
pub(super) fn guarded(part: impl IntoElement) -> Div {
    guard(div().min_w_0()).child(part)
}

/// Keeps a press on `part` from reaching the bar, for a part that is already an element.
pub(super) fn guard<E: InteractiveElement>(part: E) -> E {
    part.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// The YouTube Music layout the listener chose.
pub(crate) fn youtube_layout(cx: &App) -> YouTubeBarLayout {
    Maple::global(cx).settings.read(cx).youtube_bar_layout()
}

/// Joins the buttons into one Material connected group; a narrow bar leaves shuffle and repeat out.
fn group(id: &'static str, first: Option<Button>, second: Option<Button>) -> Connected {
    [first, second]
        .into_iter()
        .flatten()
        .fold(Connected::new(id), |group, button| {
            group.half(button, false)
        })
}

/// Whether the player bar draws the YouTube Music layout.
pub(crate) fn is_youtube(cx: &App) -> bool {
    Maple::global(cx).settings.read(cx).player_style() != PlayerStyle::Quiet
}
