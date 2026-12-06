use std::cell::Cell;
use std::rc::Rc;

use gpui::Pixels;
use gpui::accesskit::{Role, Toggled};
use gpui::prelude::*;
use gpui::{AnyElement, App, Div, ElementId, Global, SharedString, Window, div, px};
use ui::{ActiveTheme as _, Button, OptionCard, Room, SwitchRow, TabBar};

use super::SettingsView;

/// The space between the tiles of a group, and the corners where two tiles meet: Material 3's
/// connected list, whose outer corners are the group's and whose inner ones stay small.
const TILE_GAP: Pixels = px(2.);
const TILE_INNER: Pixels = px(4.);
/// A tile's padding around its row. A row that is one control reaches back out over it, so its
/// hover fills the tile to the edges.
const TILE_PAD_X: Pixels = px(12.);
const TILE_PAD_Y: Pixels = px(4.);

/// The tile the row being built stands on: its top and bottom corners, and whether the row is one
/// control, which lights the whole tile on hover. A group sets it while it builds each row.
pub(crate) struct Tile {
    top: Pixels,
    bottom: Pixels,
    lit: Cell<bool>,
}

impl Global for Tile {}

/// What a segmented control does with the option picked in it.
type Pick<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// One row of a group: the label and optional explanation at the start, the control at the end.
/// It stands at least one list row tall, with no inset, so labels line up with group headings.
/// The label and explanation are text in the accessibility tree, but nothing ties them to the
/// control, so the caller names a switch, picker or segmented control after the row as well.
#[derive(IntoElement)]
pub(crate) struct Row {
    title: SharedString,
    detail: Option<SharedString>,
    control: AnyElement,
    yielding: bool,
}

impl Row {
    pub(crate) fn new(title: SharedString, control: AnyElement) -> Self {
        Self {
            title,
            detail: None,
            control,
            yielding: false,
        }
    }

    /// Lets the control give up width before the label does, for a text field that still works
    /// narrowed while a cut label says nothing.
    pub(crate) fn yielding(mut self) -> Self {
        self.yielding = true;
        self
    }

    /// Adds a muted explanation below the label. It wraps well short of the control, so a long
    /// one never runs up against a switch or picker.
    pub(crate) fn detail(mut self, detail: SharedString) -> Self {
        self.detail = Some(detail);
        self
    }
}

impl RenderOnce for Row {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            title,
            detail,
            control,
            yielding,
        } = self;
        let theme = *cx.theme();

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .min_h(theme.metrics.list_row)
            .child(
                div()
                    .map(|this| match yielding {
                        true => this.flex_none(),
                        false => this.flex_1().min_w_0(),
                    })
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        ui::spoken(
                            SharedString::from(format!("settings-row-{title}")),
                            title.clone(),
                        )
                        .truncate(),
                    )
                    .children(detail.map(|detail| {
                        div()
                            .id(SharedString::from(format!("settings-row-detail-{title}")))
                            .role(Role::Paragraph)
                            .aria_label(detail.clone())
                            .pr_8()
                            .text_size(theme.text(ui::Text::Small))
                            .text_color(theme.muted_foreground)
                            .child(detail)
                    })),
            )
            .child(
                div()
                    .map(|this| match yielding {
                        true => this.flex_1().min_w_0().flex().justify_end(),
                        false => this.flex_none(),
                    })
                    .child(control),
            )
    }
}

impl SettingsView {
    /// A plain row: the label and the control.
    pub(super) fn row(&self, title: SharedString, control: AnyElement) -> AnyElement {
        Row::new(title, control).into_any_element()
    }

    /// A row whose control narrows before its label is cut, for a text field.
    pub(super) fn yielding_row(&self, title: SharedString, control: AnyElement) -> AnyElement {
        Row::new(title, control).yielding().into_any_element()
    }

    /// A row whose choice is drawn as option cards: the label on a row of its own, then the
    /// cards across the column under it.
    pub(super) fn stacked(&self, title: SharedString, cards: impl IntoElement) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .pb_3()
            .child(Row::new(title, div().into_any_element()))
            .child(cards)
            .into_any_element()
    }
}

/// What an option card says to screen readers. The card draws its name but puts nothing in the
/// accessibility tree by itself, so each settings page announces its cards through this.
pub(super) trait Announced: StatefulInteractiveElement + Sized {
    /// Announces the card as the radio button at `place` among `count` options, named `name`
    /// and checked while `chosen`.
    fn choice(self, name: SharedString, chosen: bool, place: usize, count: usize) -> Self {
        self.role(Role::RadioButton)
            .aria_label(name)
            .aria_toggled(Toggled::from(chosen))
            .aria_position_in_set(place + 1)
            .aria_size_of_set(count)
    }
}

impl Announced for OptionCard {}

/// A choice between a few options as one segmented control, each option a segment with its
/// label and the `chosen` one lit. `pick` hears the option a click lands on.
pub(super) fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    options: impl IntoIterator<Item = (T, SharedString)>,
    chosen: T,
    pick: impl Fn(&T, &mut Window, &mut App) + 'static,
) -> TabBar {
    let pick: Pick<T> = Rc::new(pick);

    TabBar::new(id)
        .flex_none()
        .items(
            options
                .into_iter()
                .enumerate()
                .map(|(index, (option, label))| {
                    let pick = pick.clone();
                    Button::new((id, index))
                        .label(label)
                        .small()
                        .ghost()
                        .selected(option == chosen)
                        .on_click(move |_, window, cx| pick(&option, window, cx))
                }),
        )
}

/// A row that opens a page of its own: the label, the value chosen there in muted text, and a
/// chevron. The whole row is the button.
pub(super) fn drill(
    id: impl Into<ElementId>,
    title: SharedString,
    value: Option<SharedString>,
    cx: &App,
) -> Button {
    whole(id, title, value, "icons/chevron-right.svg", cx)
}

/// A row that opens something outside Maple, a page in the browser or a file, marked so.
pub(super) fn outward(
    id: impl Into<ElementId>,
    title: SharedString,
    value: Option<SharedString>,
    cx: &App,
) -> Button {
    whole(id, title, value, "icons/external-link.svg", cx)
}

/// A row that is one button from edge to edge, ending in `trailing`. It fills its tile, so its
/// hover reaches the tile's edges and its label still lines up with the rows around it.
fn whole(
    id: impl Into<ElementId>,
    title: SharedString,
    value: Option<SharedString>,
    trailing: &'static str,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .label(title)
        .when_some(value, Button::detail)
        .trailing(trailing)
        .gap_3()
        .bare()
        .map(|row| fill_tile(row, cx))
}

/// A row that adds one more of what the group above lists, the last tile of the group: its icon
/// and label in the accent, starting where the rows' labels do.
pub(super) fn adding(
    id: impl Into<ElementId>,
    label: SharedString,
    icon: &'static str,
    cx: &App,
) -> Button {
    Button::new(id)
        .ghost()
        .icon(icon)
        .label(label)
        .tint(cx.theme().primary)
        .gap_3()
        .justify_start()
        .bare()
        .map(|row| fill_tile(row, cx))
}

/// A row whose only control is a switch, the whole row the switch. It fills its tile as a
/// `whole` row does.
pub(super) fn switch_row(
    id: impl Into<ElementId>,
    title: SharedString,
    checked: bool,
    cx: &App,
) -> SwitchRow {
    SwitchRow::new(id, title, checked)
        .py(TILE_PAD_Y)
        .bare()
        .map(|row| fill_tile(row, cx))
}

/// Spreads a row that is one control over the whole tile it stands on, out over the tile's
/// padding so all of it takes the press, and has the tile light up under the pointer. The row
/// draws no fill of its own, so its press shrinks only what it shows. Its corners are the
/// tile's, for its focus ring.
fn fill_tile<E: Styled>(row: E, cx: &App) -> E {
    let (top, bottom) = match cx.try_global::<Tile>() {
        Some(tile) => {
            tile.lit.set(true);
            (tile.top, tile.bottom)
        }
        None => {
            let lone = tile_corners(0, 1, cx);
            (lone.top, lone.bottom)
        }
    };
    row.mx(-TILE_PAD_X)
        .my(-TILE_PAD_Y)
        .px(TILE_PAD_X)
        .min_h(cx.theme().metrics.list_row + TILE_PAD_Y * 2.)
        .rounded_t(top)
        .rounded_b(bottom)
}

/// The top and bottom corners of tile `index` of `count`: the group's own at its ends, small
/// where two tiles meet.
pub(crate) fn tile_corners(index: usize, count: usize, cx: &App) -> Tile {
    let outer = ui::corners(cx.theme().radius);
    let inner = TILE_INNER.min(outer);
    Tile {
        top: match index == 0 {
            true => outer,
            false => inner,
        },
        bottom: match index + 1 == count {
            true => outer,
            false => inner,
        },
        lit: Cell::new(false),
    }
}

/// Starts tile `index` of a connected group of `count`, for the row about to be built on it,
/// which [`tile`] then sets on it. The group calls [`tiles_done`] after its last row.
pub(crate) fn tile_start(index: usize, count: usize, cx: &mut App) {
    let tile = tile_corners(index, count, cx);
    cx.set_global(tile);
}

/// Lets go of the corners the last tile set, if a tile set any: a group of cards alone has none.
pub(crate) fn tiles_done(cx: &mut App) {
    if cx.has_global::<Tile>() {
        cx.remove_global::<Tile>();
    }
}

/// Sets `row` on the tile [`tile_start`] began, Material 3's connected list item.
pub(crate) fn tile(row: impl IntoElement, cx: &App) -> Div {
    let lone;
    let tile = match cx.try_global::<Tile>() {
        Some(tile) => tile,
        None => {
            lone = tile_corners(0, 1, cx);
            &lone
        }
    };
    surface(row, tile, cx)
}

/// `row` on a filled tile shaped as `tile`, lit under the pointer when the row is one control.
pub(crate) fn surface(row: impl IntoElement, tile: &Tile, cx: &App) -> Div {
    let theme = cx.theme();
    let lit = theme.muted.blend(theme.secondary_hover);
    div()
        .px(TILE_PAD_X)
        .py(TILE_PAD_Y)
        .bg(theme.muted)
        .rounded_t(tile.top)
        .rounded_b(tile.bottom)
        .when(tile.lit.get(), |tile| {
            tile.hover(move |style| style.bg(lit))
        })
        .child(row)
}

/// The column the tiles of a group stand in, `TILE_GAP` apart with no line between them.
pub(crate) fn tiles(tiles: impl IntoIterator<Item = Div>) -> Div {
    div().flex().flex_col().gap(TILE_GAP).children(tiles)
}

/// The grid option cards stand in: `columns` across where the page is wide, fewer as it narrows.
pub(super) fn grid(columns: u16, window: &Window, cx: &App) -> Div {
    let columns = match super::Layout::of(window, cx).room() {
        Room::Tight => columns.min(2),
        Room::Snug => columns.min(3),
        Room::Roomy => columns.min(4),
        Room::Wide | Room::Vast => columns,
    };
    div().grid().grid_cols(columns.max(1)).gap_3()
}
