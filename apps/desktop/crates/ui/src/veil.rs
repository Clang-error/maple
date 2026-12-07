use gpui::prelude::*;
use gpui::{Div, Hsla, Pixels, Window, div, px};

use crate::snapped;

/// How many strips the blur fades out through. They cost nothing beyond a quad each, so more of
/// them only make the fade smoother.
const STRIPS: usize = 64;
/// How far past its parent a band runs while its blur eases out to nothing, so the blur ends on
/// the content beyond the chrome rather than in a line along the chrome's edge.
const RUN: f32 = 40.;
/// How much of the parent's depth, from `edge`, holds the full blur before it starts to ease.
const HOLD: f32 = 0.75;

/// Which side of a veil holds the full blur. The other one is clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VeilEdge {
    Top,
    Bottom,
}

/// Whether backdrop blurs are drawn at all. `MAPLE_BLUR=0` turns them off for a renderer that
/// cannot afford them, and every haze falls back to its flat colour.
pub fn effects() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("MAPLE_BLUR").as_deref() != Ok("0"))
}

/// A band that blurs what passes under it, at full strength along `edge` and across most of its
/// parent, then easing out along an S-curve that reaches nothing `RUN` past the parent, so chrome
/// floating over content stays readable and the blur melts into the content with no edge. It
/// anchors itself to `edge` of its parent, which has to be `height` deep and `relative`, and
/// runs out past the parent's other side.
///
/// The renderer blurs a run of consecutive backdrops once, by the widest radius among them, and
/// honours each one's opacity, so the strips cost one blur pass a frame. Interleaving anything
/// between them splits that into a pass each, which lags. A backdrop inside a layer that carries
/// a paint filter is dropped, so the band only blurs while nothing above it scales or fades. With
/// effects off there is no blur to fade and the parent's depth is the plain colour instead. The
/// Blur UI setting never reaches it: a band is there to keep what floats over it readable, not
/// for the look of it.
///
/// `corner` rounds the two corners along `edge`, for a band flush with a rounded window.
pub fn veil(
    edge: VeilEdge,
    height: Pixels,
    blur: Pixels,
    background: Hsla,
    corner: Option<Pixels>,
    window: &Window,
) -> Div {
    let round = move |strip: Div, radius: Pixels| match edge {
        VeilEdge::Top => strip.rounded_t(radius),
        VeilEdge::Bottom => strip.rounded_b(radius),
    };
    let depth = height + px(RUN);
    let held = height * HOLD;
    // How strong the blur is `at` this far from `edge`: whole across the held depth, then an
    // S-curve down to nothing at the band's far end.
    let strength = move |at: Pixels| {
        let t = ((at - held) / (depth - held)).clamp(0., 1.);
        1. - t * t * (3. - 2. * t)
    };
    let mut cuts: Vec<Pixels> = (0..=STRIPS)
        .map(|slice| snapped(depth * (slice as f32 / STRIPS as f32), window))
        .collect();
    // A strip clamps its radius to half its own height, so the strips along the edge merge
    // into one tall enough to carry the corner.
    if let Some(radius) = corner {
        let merged = snapped(radius * 2., window).min(depth);
        cuts.retain(|at| *at == Pixels::ZERO || *at >= merged);
        cuts.insert(1, merged);
    }
    let strips = cuts
        .windows(2)
        .enumerate()
        .filter_map(move |(slice, span)| {
            let cut = span[1] - span[0];
            (cut > Pixels::ZERO).then(|| {
                div()
                    .flex_none()
                    .w_full()
                    .h(cut)
                    .when_some(corner.filter(|_| slice == 0), round)
                    .opacity(strength(span[0] + cut / 2.))
                    .backdrop_blur(blur)
            })
        })
        .collect::<Vec<_>>();
    let anchored = move |band: Div| match edge {
        VeilEdge::Top => band.top_0(),
        VeilEdge::Bottom => band.bottom_0(),
    };

    match effects() {
        // Strips run from `edge` outward, so along the bottom they stack upward.
        true => anchored(div().absolute().left_0().right_0().h(depth))
            .flex()
            .map(|band| match edge {
                VeilEdge::Top => band.flex_col(),
                VeilEdge::Bottom => band.flex_col_reverse(),
            })
            .children(strips),
        false => div()
            .absolute()
            .inset_0()
            .when_some(corner, round)
            .bg(background),
    }
}
