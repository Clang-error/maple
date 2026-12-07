use gpui::prelude::*;
use gpui::{Div, Hsla, Pixels, Window, div, px};

use crate::snapped;

/// How many strips each blur fades out through. They cost nothing beyond a quad each, so more of
/// them only make the fade smoother.
const STRIPS: usize = 32;
/// How far past its parent a band runs while its blur eases out to nothing, so the blur ends on
/// the content beyond the chrome rather than in a line along the chrome's edge.
const RUN: f32 = 40.;
/// The blurs a band stacks, strongest first: each one's radius as a share of the band's blur, and
/// how deep it reaches, as a share of the parent's depth plus a share of `RUN`. Every blur holds
/// across the first part of its reach and eases out over the rest, so the radius falls step by
/// step towards the content instead of one blur fading in strength.
const LAYERS: [(f32, f32, f32); 4] = [
    (1., 0.9, 0.),
    (0.55, 1., 0.3),
    (0.28, 1., 0.65),
    (0.11, 1., 1.),
];
/// The share of a blur's reach it holds at full strength before easing out.
const HOLD: f32 = 0.55;
/// The alpha of the quad that parts two blurs: above nothing, so it is painted, and far below
/// anything a screen can show.
const PARTING: f32 = 0.002;
/// How much of `background` lies over the blur along `edge`, so bright content passing under
/// the chrome cannot glow behind its controls. It eases out with the outermost blur.
const SCRIM: f32 = 0.78;
/// How many steps the scrim eases out through.
const SCRIM_STEPS: usize = 32;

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

/// A band that blurs what passes under it, at full strength along `edge` and easing into the
/// content past its parent: several blurs of falling radius, each reaching further than the one
/// before, so sharpness comes back gradually and the last one ends at nothing `RUN` past the
/// parent. It anchors itself to `edge` of its parent, which has to be `height` deep and
/// `relative`, and runs out past the parent's other side.
///
/// The renderer blurs a run of consecutive backdrops once, by the widest radius among them, and
/// honours each one's opacity, so each blur is one run of strips, parted from the next by an
/// unseen quad that makes it a pass of its own: a band costs one blur pass per layer. A backdrop
/// inside a layer that carries a paint filter is dropped, so the band only blurs while nothing
/// above it scales or fades. With effects off there is no blur to fade and the parent's depth is
/// the plain colour instead. The Blur UI setting never reaches it: a band is there to keep what
/// floats over it readable, not for the look of it.
///
/// Over the blurs lies a scrim of `background`, the surface the chrome floats over, strong along
/// `edge` and easing out with the blur, so bright content never glows behind the chrome's
/// controls.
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
    let anchored = move |band: Div| match edge {
        VeilEdge::Top => band.top_0(),
        VeilEdge::Bottom => band.bottom_0(),
    };
    // One blur: a run of strips from `edge` out to `reach`, whole across the held part of it and
    // then an S-curve down to nothing.
    let layer = move |radius: Pixels, reach: Pixels| {
        let held = reach * HOLD;
        let strength = move |at: Pixels| {
            let t = ((at - held) / (reach - held)).clamp(0., 1.);
            1. - t * t * (3. - 2. * t)
        };
        let mut cuts: Vec<Pixels> = (0..=STRIPS)
            .map(|slice| snapped(reach * (slice as f32 / STRIPS as f32), window))
            .collect();
        // A strip clamps its radius to half its own height, so the strips along the edge merge
        // into one tall enough to carry the corner.
        if let Some(radius) = corner {
            let merged = snapped(radius * 2., window).min(reach);
            cuts.retain(|at| *at == Pixels::ZERO || *at >= merged);
            cuts.insert(1, merged);
        }
        let strips = cuts
            .windows(2)
            .enumerate()
            .filter_map(|(slice, span)| {
                let cut = span[1] - span[0];
                (cut > Pixels::ZERO).then(|| {
                    div()
                        .flex_none()
                        .w_full()
                        .h(cut)
                        .when_some(corner.filter(|_| slice == 0), round)
                        .opacity(strength(span[0] + cut / 2.))
                        .backdrop_blur(radius)
                })
            })
            .collect::<Vec<_>>();
        anchored(div().absolute().left_0().right_0().h(reach))
            .flex()
            .map(|band| match edge {
                VeilEdge::Top => band.flex_col(),
                VeilEdge::Bottom => band.flex_col_reverse(),
            })
            .children(strips)
    };
    // Paints a quad no one can see, so the blurs on either side of it stay passes of their own
    // rather than one at the widest radius.
    let parting = || {
        anchored(div().absolute().left_0().w(px(1.)).h(px(1.))).bg(gpui::black().opacity(PARTING))
    };
    let layers = LAYERS
        .iter()
        .enumerate()
        .flat_map(|(at, (share, depth, run))| {
            let reach = height * *depth + px(RUN * run);
            [
                (at > 0).then(|| parting().into_any_element()),
                Some(layer(blur * *share, reach).into_any_element()),
            ]
        })
        .flatten()
        .collect::<Vec<_>>();

    // The scrim: the surface's own colour over the blurs, strong along `edge` and easing out
    // along the same curve as the outermost blur, so the haze darkens towards the chrome and
    // melts into the content.
    let reach = height + px(RUN);
    let held = reach * HOLD;
    let scrim = (0..SCRIM_STEPS).map(|step| {
        let from = snapped(reach * (step as f32 / SCRIM_STEPS as f32), window);
        let to = snapped(reach * ((step + 1) as f32 / SCRIM_STEPS as f32), window);
        let t = ((from + (to - from) / 2. - held) / (reach - held)).clamp(0., 1.);
        div()
            .flex_none()
            .w_full()
            .h(to - from)
            .when_some(corner.filter(|_| step == 0), round)
            .bg(background.opacity(SCRIM * (1. - t * t * (3. - 2. * t))))
    });
    let scrim = anchored(div().absolute().left_0().right_0().h(reach))
        .flex()
        .map(|band| match edge {
            VeilEdge::Top => band.flex_col(),
            VeilEdge::Bottom => band.flex_col_reverse(),
        })
        .children(scrim);

    match effects() {
        true => div().absolute().inset_0().children(layers).child(scrim),
        false => div()
            .absolute()
            .inset_0()
            .when_some(corner, round)
            .bg(background),
    }
}
