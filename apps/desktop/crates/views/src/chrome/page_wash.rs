//! The cover wash of an album or playlist page, decided from the page's state rather than from
//! a render, so the backdrop, the title bar and both sidebars read one value and one fade
//! progress in the same frame and the whole window changes as one.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{App, Context, Entity, Global, Hsla, Task, WeakEntity, Window};
use router::Destination;
use state::Detail;
use ui::{ActiveTheme as _, Motion};

use super::Expanded;

/// How much of its edge colour the chrome keeps where it sits bare over the full wash, enough
/// to still part the areas.
const WASHED_EDGE: f32 = 0.5;

/// What the shown page asks of the wash.
enum Want {
    /// No wash: another page, the expanded player, or a cover with no colour.
    Clear,
    /// The page has not said yet, while it loads, so the wash stands as it is.
    Keep,
    /// The wash in the colour of the cover at this address.
    Cover(String),
}

/// The wash's target and where its fade stands. Every reader samples it at `now`, which moves
/// once per frame, so they all draw the same step.
pub(crate) struct PageWash {
    /// The album and playlist page states, dropped with the screens they belong to.
    details: Vec<WeakEntity<Detail>>,
    /// The cover the wash follows, so an unchanged page does not fade again.
    cover: Option<String>,
    load: Option<Task<()>>,
    /// The raw cover hue and strength the fade started from.
    from: Option<Hsla>,
    from_strength: f32,
    /// The raw cover hue the fade runs to, `None` to fade out.
    to: Option<Hsla>,
    since: Instant,
    now: Instant,
    span: Duration,
}

struct Installed(Entity<PageWash>);

impl Global for Installed {}

impl PageWash {
    pub(crate) fn entity(cx: &mut App) -> Entity<Self> {
        if cx.try_global::<Installed>().is_none() {
            let wash = cx.new(Self::new);
            cx.set_global(Installed(wash));
        }
        cx.global::<Installed>().0.clone()
    }

    fn new(cx: &mut Context<Self>) -> Self {
        cx.observe(&router::trail(cx), |this, _, cx| this.follow(cx))
            .detach();
        cx.observe_global::<Expanded>(|this, cx| this.follow(cx))
            .detach();
        let now = Instant::now();
        Self {
            details: Vec::new(),
            cover: None,
            load: None,
            from: None,
            from_strength: 0.,
            to: None,
            since: now,
            now,
            span: Duration::ZERO,
        }
    }

    /// Follows an album's or a playlist's page state, so its cover washes the window while it
    /// is the page shown.
    pub(crate) fn watch(detail: Entity<Detail>, cx: &mut App) {
        Self::entity(cx).update(cx, |this, cx| {
            cx.observe(&detail, |this, _, cx| this.follow(cx)).detach();
            this.details.retain(|detail| detail.upgrade().is_some());
            this.details.push(detail.downgrade());
            this.follow(cx);
        });
    }

    /// The wash's colour, themed, and its strength from 0 to 1 in this frame, `None` while
    /// nothing washes the window.
    pub(crate) fn shown(cx: &App) -> Option<(Hsla, f32)> {
        let wash = cx.try_global::<Installed>()?.0.read(cx);
        let (hue, strength) = wash.at(wash.now);
        let theme = cx.theme();
        hue.filter(|_| strength > 0.)
            .map(|hue| (theme.primary_of(hue), strength))
    }

    /// How much of a chrome surface's own fill shows: all of it with no wash, none under the
    /// full wash, so the surface crossfades with the wash.
    pub(crate) fn fill(cx: &App) -> f32 {
        1. - Self::shown(cx).map_or(0., |(_, strength)| strength)
    }

    /// How much of its edge colour a chrome surface keeps, from all of it with no wash down
    /// to `WASHED_EDGE` under the full wash.
    pub(crate) fn edge(cx: &App) -> f32 {
        1. - (1. - WASHED_EDGE) * Self::shown(cx).map_or(0., |(_, strength)| strength)
    }

    /// Keeps the fade moving: while it runs, the start of the next frame steps `now` and
    /// redraws every reader together. The backdrop calls this from its render, once a frame.
    pub(crate) fn tick(window: &mut Window, cx: &mut App) {
        let wash = Self::entity(cx);
        let read = wash.read(cx);
        if read.now >= read.since + read.span {
            return;
        }
        window.on_next_frame(move |_, cx| {
            wash.update(cx, |wash, cx| {
                wash.now = Instant::now();
                cx.notify();
            })
        });
    }

    /// The raw hue and strength at `now`. A new colour blends from the old one, a fade in
    /// takes the new colour at once, and a fade out keeps the old one.
    fn at(&self, now: Instant) -> (Option<Hsla>, f32) {
        let progress = match self.span.is_zero() {
            true => 1.,
            false => ui::css_ease(
                (now.saturating_duration_since(self.since).as_secs_f32() / self.span.as_secs_f32())
                    .min(1.),
            ),
        };
        match (self.from, self.to) {
            (_, None) => (self.from, self.from_strength * (1. - progress)),
            (Some(from), Some(to)) if self.from_strength > 0. => (
                Some(ui::mix(from, to, progress)),
                self.from_strength + (1. - self.from_strength) * progress,
            ),
            (_, Some(to)) => (
                Some(to),
                self.from_strength + (1. - self.from_strength) * progress,
            ),
        }
    }

    /// What the page shown asks for.
    fn want(&self, cx: &App) -> Want {
        if super::expanded_shown(cx) {
            return Want::Clear;
        }
        let id = match router::trail(cx).read(cx).current() {
            Destination::Album(id) | Destination::Playlist(id) => id,
            _ => return Want::Clear,
        };
        let Some(detail) = self
            .details
            .iter()
            .filter_map(WeakEntity::upgrade)
            .find(|detail| detail.read(cx).id() == Some(id.as_ref()))
        else {
            return Want::Keep;
        };
        let detail = detail.read(cx);
        match (detail.header(), detail.is_loading()) {
            (Some(header), _) => match &header.cover {
                Some(cover) => Want::Cover(cover.clone()),
                None => Want::Clear,
            },
            (None, true) => Want::Keep,
            (None, false) => Want::Clear,
        }
    }

    /// Turns the wash towards what the page shown asks for, once its cover's colour is known.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let cover = match self.want(cx) {
            Want::Keep => return,
            Want::Clear => None,
            Want::Cover(cover) => Some(cover),
        };
        if cover == self.cover {
            return;
        }
        self.cover = cover.clone();
        self.load = None;
        let Some(cover) = cover else {
            self.retarget(None, cx);
            return;
        };
        if let Some(palette) = ui::cover_palette(&cover, cx) {
            self.retarget(palette.primary, cx);
            return;
        }
        let palette = ui::palette(cover, cx);
        self.load = Some(cx.spawn(async move |this, cx| {
            let palette = palette.await;
            this.update(cx, |this, cx| this.retarget(palette.primary, cx))
                .ok();
        }));
    }

    /// Starts a fade from wherever the wash stands now to `hue`.
    fn retarget(&mut self, hue: Option<Hsla>, cx: &mut Context<Self>) {
        if hue == self.to {
            return;
        }
        let now = Instant::now();
        let (from, strength) = self.at(now);
        self.from = from;
        self.from_strength = strength;
        self.to = hue;
        self.since = now;
        self.now = now;
        self.span = match cx.reduce_motion() {
            true => Duration::ZERO,
            false => Motion::Base.span(),
        };
        cx.notify();
    }
}
