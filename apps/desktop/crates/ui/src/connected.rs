use std::f32::consts::PI;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Div, ElementId, Hsla, Interactivity,
    MouseButton, Pixels, SharedString, Stateful, StyleRefinement, Window, div, point, px,
};

use crate::button::Button;
use crate::motion::{Springs, Sprung, mix, paced};
use crate::theme::ActiveTheme as _;

/// The gap between two halves of the group.
const GAP: Pixels = px(2.);
/// How wide a half is, as a multiple of its height.
const WIDTH: f32 = 1.2;
/// How much wider than a half the lead is.
const LEAD_WIDTH: f32 = 1.5;
/// How much of the accent a chosen half takes over the secondary fill, and how much more it
/// takes under the pointer.
const TONE: f32 = 0.28;
const TONE_HOVER: f32 = 0.12;
/// How long the pop of a half turning on lasts, before the listener's pace stretches it.
const POP: std::time::Duration = std::time::Duration::from_millis(180);
/// How far the pop grows a half at its peak.
const POP_SCALE: f32 = 1.15;
/// How far the ring of the pop spreads, and how opaque it starts.
const RING: Pixels = px(6.);
const RING_ALPHA: f32 = 0.35;
/// How much wider a held half grows, and how much narrower its neighbours get to make room.
const PRESS_GROW: f32 = 1.15;
const PRESS_YIELD: f32 = 0.9;
/// How far a held half's inner corners round from the group's small corners towards a pill.
const PRESS_ROUND: f32 = 0.5;
/// How close, in pixels, a width or corner counts as landed.
const REST: f32 = 0.25;

/// One half of a group: its button, whether it is the chosen one, and the lead's own colours.
struct Half {
    button: Button,
    on: bool,
    lead: Option<Lead>,
}

/// The colours of the lead half, which keeps them whatever its state.
#[derive(Clone, Copy)]
struct Lead {
    fill: Hsla,
    hover: Hsla,
    ink: Hsla,
}

/// What a half remembers between frames, to pop when it turns on.
struct Popped {
    on: bool,
    turns: usize,
}

/// The held half of a group and where each half's width and corners stand, so a press and a
/// half turning on move them on bounce-free springs rather than jumping.
#[derive(Default)]
struct Shapes {
    held: Option<usize>,
    halves: Vec<Shape>,
}

struct Shape {
    width: Sprung,
    left: Sprung,
    right: Sprung,
}

/// A connected button group, such as thumbs-down and thumbs-up, or the whole transport. The
/// halves sit a hair apart, round on the outer ends and small on the inner corners, filled with
/// the secondary colour, as Material 3's connected button group. A half that is on rounds into a
/// pill. Holding one widens it while its neighbours narrow to make room. The chosen half takes a
/// tint of the accent and pops when it turns on, or with [`Connected::filled`] fills with the
/// primary colour instead. A lone half is round all the way.
#[derive(IntoElement)]
pub struct Connected {
    id: ElementId,
    base: Stateful<Div>,
    name: Option<SharedString>,
    halves: Vec<Half>,
    height: Option<Pixels>,
    filled: bool,
}

impl Connected {
    #[track_caller]
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            name: None,
            halves: Vec::new(),
            height: None,
            filled: false,
        }
    }

    /// What a screen reader calls the group, already resolved from Fluent.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// How tall every half is, instead of the theme's control height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Fills a chosen half with the primary colour, with no pop, as a group of toggles.
    pub fn filled(mut self) -> Self {
        self.filled = true;
        self
    }

    /// Adds a half after the ones before it. `on` marks it chosen: it takes the tint and
    /// announces as toggled on. Its icon, tooltip and click stay the caller's.
    pub fn half(mut self, button: Button, on: bool) -> Self {
        self.halves.push(Half {
            button,
            on,
            lead: None,
        });
        self
    }

    /// Adds the group's main half, wider than the rest and in its own colours, such as play
    /// in the cover's colour. `on` rounds it into a pill, as play while it plays.
    pub fn lead(mut self, button: Button, on: bool, fill: Hsla, hover: Hsla, ink: Hsla) -> Self {
        self.halves.push(Half {
            button,
            on,
            lead: Some(Lead { fill, hover, ink }),
        });
        self
    }
}

impl Styled for Connected {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Connected {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for Connected {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let Self {
            id,
            mut base,
            name,
            halves,
            height,
            filled,
        } = self;
        let theme = *cx.theme();
        let overrides = std::mem::take(base.style());
        let height = height.unwrap_or(theme.metrics.control);
        let outer = height / 2.;
        let inner = theme.radius.min(outer);
        let last = halves.len().saturating_sub(1);
        let tone = mix(theme.secondary, theme.primary, TONE);
        let tone_hover = mix(theme.secondary, theme.primary, TONE + TONE_HOVER);

        let shapes_key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "shapes".into());
        let shapes = window.use_keyed_state(shapes_key, cx, |_, _| Shapes::default());
        // Where every half's width and corners are headed, from what is held and what is on.
        let held = shapes.read(cx).held;
        let targets: Vec<(f32, f32, f32)> = halves
            .iter()
            .enumerate()
            .map(|(at, half)| {
                let base = f32::from(height)
                    * WIDTH
                    * match half.lead {
                        Some(_) => LEAD_WIDTH,
                        None => 1.,
                    };
                let width = base
                    * match held {
                        Some(held) if held == at => PRESS_GROW,
                        Some(held) if held.abs_diff(at) == 1 => PRESS_YIELD,
                        _ => 1.,
                    };
                let pressed = held == Some(at);
                let corner = |end: bool| {
                    let rest = match end {
                        true => outer,
                        false => inner,
                    };
                    f32::from(match (half.on, pressed && !end) {
                        (true, _) => outer,
                        (false, true) => inner + (outer - inner) * PRESS_ROUND,
                        (false, false) => rest,
                    })
                };
                (width, corner(at == 0), corner(at == last))
            })
            .collect();
        let config = match held {
            Some(_) => Springs::PRESS,
            None => Springs::RESIZE,
        };
        let shaped: Vec<(f32, f32, f32)> = shapes.update(cx, |shapes, cx| {
            // a group that gained or lost a half, as a narrow bar drops two, starts over at rest
            if shapes.halves.len() != targets.len() {
                shapes.halves = targets
                    .iter()
                    .map(|&(width, left, right)| Shape {
                        width: Sprung::at(width),
                        left: Sprung::at(left),
                        right: Sprung::at(right),
                    })
                    .collect();
            }
            shapes
                .halves
                .iter_mut()
                .zip(&targets)
                .map(|(shape, &(width, left, right))| {
                    (
                        shape.width.follow(width, config, REST, window, cx),
                        shape.left.follow(left, config, REST, window, cx),
                        shape.right.follow(right, config, REST, window, cx),
                    )
                })
                .collect()
        });

        let halves =
            halves
                .into_iter()
                .zip(shaped)
                .enumerate()
                .map(|(at, (half, (width, left, right)))| {
                    let Half { button, on, lead } = half;
                    let (left, right) = (px(left), px(right));
                    let (fill, hover, ink) = match (lead, on, filled) {
                        (Some(lead), _, _) => (lead.fill, lead.hover, lead.ink),
                        (None, true, true) => {
                            (theme.primary, theme.primary_hover, theme.primary_foreground)
                        }
                        (None, true, false) => (tone, tone_hover, theme.primary),
                        (None, false, _) => (
                            theme.secondary,
                            theme.secondary_hover,
                            theme.muted_foreground,
                        ),
                    };
                    // the width is the press, so the button keeps its size rather than shrinking too
                    let button = button
                        .steady()
                        .fill(fill, hover)
                        .tint(ink)
                        .when(lead.is_none(), |button| button.toggled(on))
                        .h(height)
                        .w(px(width))
                        .rounded_l(left)
                        .rounded_r(right);

                    let hold = shapes.clone();
                    let release = shapes.clone();
                    let release_out = shapes.clone();
                    let wrapper = div()
                        .flex_none()
                        .rounded_l(left)
                        .rounded_r(right)
                        // the button keeps the press to itself, so the capture phase sees it first
                        .capture_any_mouse_down(move |event, _, cx| {
                            if event.button == MouseButton::Left {
                                hold.update(cx, |shapes, cx| {
                                    shapes.held = Some(at);
                                    cx.notify();
                                });
                            }
                        })
                        .capture_any_mouse_up(move |event, _, cx| {
                            if event.button == MouseButton::Left {
                                let_go(&release, cx);
                            }
                        })
                        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                            let_go(&release_out, cx);
                        })
                        .child(button);

                    let key = ElementId::NamedChild(
                        std::sync::Arc::new(id.clone()),
                        format!("pop-{at}").into(),
                    );
                    let popped =
                        window.use_keyed_state(key.clone(), cx, |_, _| Popped { on, turns: 0 });
                    let turns = popped.update(cx, |popped, _| {
                        if on && !popped.on {
                            popped.turns += 1;
                        }
                        popped.on = on;
                        popped.turns
                    });
                    match on && turns > 0 && !filled && lead.is_none() {
                        true => wrapper
                            .with_animation(
                                ElementId::NamedChild(
                                    std::sync::Arc::new(key),
                                    turns.to_string().into(),
                                ),
                                Animation::new(paced(POP)),
                                move |wrapper, t| {
                                    let swell = (t * PI).sin();
                                    wrapper
                                        .layer_scale(1. + (POP_SCALE - 1.) * swell)
                                        .shadow(vec![BoxShadow {
                                            color: theme.primary.opacity(RING_ALPHA * (1. - t)),
                                            offset: point(px(0.), px(0.)),
                                            blur_radius: px(0.),
                                            spread_radius: RING * t,
                                            inset: false,
                                        }])
                                },
                            )
                            .into_any_element(),
                        false => wrapper.into_any_element(),
                    }
                });

        let mut group = base
            .role(gpui::accesskit::Role::Group)
            .when_some(name, |this, name| this.aria_label(name))
            .flex()
            .flex_none()
            .items_center()
            .gap(GAP)
            .children(halves.collect::<Vec<AnyElement>>());
        group.style().refine(&overrides);
        group
    }
}

/// Lets go of the held half, if one is, so the group springs back.
fn let_go(shapes: &gpui::Entity<Shapes>, cx: &mut gpui::App) {
    shapes.update(cx, |shapes, cx| {
        if shapes.held.take().is_some() {
            cx.notify();
        }
    });
}
