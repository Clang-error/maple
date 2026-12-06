//! The title bar's account menu, laid out as a control centre: who is signed in and the accounts
//! to switch to on the left with the pages tied to them, and on the right tiles for the quick
//! settings (player style, theme, equalizer, lyrics, output, sessions) over the way into Settings.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Div, FontWeight, Pixels, SharedString, Stateful, Window};
use gpui::{div, px, svg};
use i18n::t;
use input::ShowMembers;
use music::StoredAccount;
use router::{Destination, SettingsPage, navigate, open_settings};
use state::{Maple, PlayerStyle, SessionState};
use ui::{ActiveTheme as _, Avatar, Initials, Menu, Picker, Popovers, Text, Theme, ThemeKind};

use crate::shared::confirm::{Confirm, Kind};

/// The control centre's measures. Every gap, and the panel's padding, is `GAP`; the cards inside
/// round to `CARD`, so the panel rounds to `CARD + GAP` and the corners nest.
const GAP: Pixels = px(10.);
const CARD: Pixels = px(10.);
const WIDTH: Pixels = px(600.);
/// The left column, for you, your accounts and your pages.
const SIDE: Pixels = px(220.);
/// The height of a page row and of an account row, and a row's side padding.
const ROW: Pixels = px(36.);
const ACCOUNT_ROW: Pixels = px(44.);
const ROW_PAD: Pixels = px(12.);
/// A tile's height, padding and the gap between tiles.
const TILE: Pixels = px(84.);
const TILE_PAD: Pixels = px(12.);
/// The chevron a quick tile shows under the pointer, and how far it reaches into the tile's
/// padding so it sits in the corner.
const TILE_OPEN: Pixels = px(24.);
const TILE_OPEN_PULL: Pixels = px(4.);
const TILE_GAP: Pixels = px(8.);
/// The profile pictures: yours in the card at the top, another account's in its row.
const AVATAR: Pixels = px(40.);
const ROW_AVATAR: Pixels = px(24.);
/// How many lines a long account name wraps onto before it is cut.
const NAME_LINES: usize = 2;
/// How strongly a tile that is on takes the accent.
const ON_TINT: f32 = 0.22;

/// The account button and its control centre. It keeps nothing between frames: every part is
/// built from the session and the settings as they are.
pub(crate) struct AccountMenu;

impl AccountMenu {
    pub(crate) fn new<T: 'static>(_cx: &mut gpui::Context<T>) -> Self {
        Self
    }

    /// The account button with its control centre, built for the session and settings as they
    /// are now.
    pub(crate) fn picker(&self, popovers: &Popovers, cx: &mut App) -> Picker {
        let theme = *cx.theme();
        let maple = Maple::global(cx);
        let session = maple.session.read(cx);
        let settings = maple.settings.read(cx);
        let signed_in = session.authenticated();
        let (name, avatar) = match session.state() {
            SessionState::SignedIn(profile) if signed_in => (
                SharedString::from(profile.display_name.clone()),
                profile.avatar.clone(),
            ),
            _ => (t!("login-guest-title"), None),
        };
        let badge = session.premium().filter(|_| signed_in);
        let slug = session
            .providers()
            .find(|info| info.active)
            .or_else(|| session.providers().next())
            .map(|info| info.slug)
            .unwrap_or_default();
        let others: Vec<StoredAccount> = session
            .accounts(slug)
            .into_iter()
            .filter(|account| !account.active)
            .collect();
        let style = settings.player_style();
        let lyrics = settings.lyrics_enabled();
        let current_theme = match settings.theme_variant() {
            Some((family, variant)) if family.variants.len() > 1 => {
                SharedString::from(format!("{} {}", family.name, variant.name))
            }
            Some((family, _)) => SharedString::from(family.name.clone()),
            None => ThemeKind::from_id(settings.theme()).label(),
        };
        let equalizer = maple.equalizer.read(cx).enabled();
        let output = maple
            .outputs
            .read(cx)
            .current()
            .map(|device| SharedString::from(device.name.clone()))
            .unwrap_or_else(|| t!("settings-output-device-system"));
        let together = state::sessions_enabled() && maple.listening.read(cx).available(cx);

        // Every action that leaves the menu closes it first.
        let leave = |open: fn(&mut App)| {
            let popover = popovers.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                popover.close();
                open(cx)
            }
        };

        let me = div()
            .flex()
            .items_center()
            .gap_3()
            .p(ROW_PAD)
            .rounded(CARD)
            .bg(card(&theme))
            .child(picture(avatar.as_deref(), &name, AVATAR))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .overflow_hidden()
                            .line_clamp(NAME_LINES)
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .children(badge.map(|premium| pill(premium, &theme))),
            );

        let switch = signed_in.then(|| {
            let rows = others.into_iter().map(|account| {
                let popover = popovers.clone();
                let id = account.id.clone();
                row(
                    SharedString::from(format!("account-stored-{}", account.id)),
                    account.name.clone(),
                    &theme,
                )
                .h(ACCOUNT_ROW)
                .child(picture(
                    account.avatar.as_deref(),
                    &account.name,
                    ROW_AVATAR,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(div().truncate().child(account.name.clone()))
                        .children(account.premium.map(|premium| {
                            muted(
                                match premium {
                                    true => t!("settings-profile-premium"),
                                    false => t!("settings-profile-free"),
                                },
                                &theme,
                            )
                        })),
                )
                .on_click(move |_, _, cx| {
                    popover.close();
                    Maple::global(cx)
                        .session
                        .clone()
                        .update(cx, |session, cx| session.switch_account(slug, &id, cx));
                })
            });
            div()
                .flex()
                .flex_col()
                .child(muted(t!("account-switch-to"), &theme).px(ROW_PAD).pb_1())
                .children(rows)
                .child(
                    page_row(
                        "account-add",
                        "icons/plus.svg",
                        t!("settings-add-account"),
                        &theme,
                    )
                    .h(ACCOUNT_ROW)
                    // the sign-in prompts live on the Account page
                    .on_click(leave(|cx| {
                        navigate(Destination::Settings(SettingsPage::Account), cx)
                    })),
                )
        });

        let sign_out = popovers.clone();
        let pages = div()
            .flex()
            .flex_col()
            .child(
                page_row(
                    "account-manage-row",
                    "icons/user-round.svg",
                    t!("tool-account"),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Account), cx)
                })),
            )
            .child(
                page_row(
                    "account-history-row",
                    "icons/rotate-ccw-clock.svg",
                    t!("nav-history"),
                    &theme,
                )
                .on_click(leave(|cx| navigate(Destination::History, cx))),
            )
            .child(match signed_in {
                true => page_row(
                    "account-sign-out",
                    "icons/log-out.svg",
                    t!("settings-sign-out"),
                    &theme,
                )
                .on_click(move |_, _, cx| {
                    sign_out.close();
                    Confirm::ask(Kind::SignOut, sign_out_now, cx)
                }),
                false => page_row(
                    "account-menu-sign-in",
                    "icons/user.svg",
                    t!("settings-sign-in"),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Account), cx)
                })),
            });

        let left = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(SIDE)
            .gap(GAP)
            .child(me)
            .children(switch)
            .child(pages);

        let sessions = popovers.clone();
        let on_off = |on: bool| match on {
            true => t!("account-on"),
            false => t!("account-off"),
        };
        let tiles = [
            Some(
                tile(
                    "account-tile-style",
                    "icons/moon.svg",
                    match style {
                        PlayerStyle::YouTubeMusic => t!("settings-player-style-youtube-music"),
                        PlayerStyle::Quiet => t!("settings-player-style-quiet"),
                    },
                    t!("settings-player-style"),
                    false,
                    leave(|cx| navigate(Destination::Settings(SettingsPage::PlayerBar), cx)),
                    &theme,
                )
                .on_click(move |_, _, cx| {
                    let style = match style {
                        PlayerStyle::Quiet => PlayerStyle::YouTubeMusic,
                        PlayerStyle::YouTubeMusic => PlayerStyle::Quiet,
                    };
                    Maple::global(cx)
                        .settings
                        .clone()
                        .update(cx, |settings, cx| settings.set_player_style(style, cx));
                }),
            ),
            Some(
                tile(
                    "account-tile-theme",
                    "icons/palette.svg",
                    current_theme,
                    t!("account-theme"),
                    false,
                    leave(|cx| navigate(Destination::Settings(SettingsPage::Appearance), cx)),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Appearance), cx)
                })),
            ),
            Some(
                tile(
                    "account-tile-equalizer",
                    "icons/sliders-horizontal.svg",
                    t!("settings-equalizer"),
                    on_off(equalizer),
                    equalizer,
                    leave(|cx| navigate(Destination::Equalizer, cx)),
                    &theme,
                )
                .on_click(move |_, _, cx| {
                    Maple::global(cx)
                        .equalizer
                        .clone()
                        .update(cx, |equalizer, cx| {
                            equalizer.set_enabled(!equalizer.enabled(), cx)
                        });
                }),
            ),
            Some(
                tile(
                    "account-tile-lyrics",
                    "icons/mic-vocal.svg",
                    t!("player-tab-lyrics"),
                    on_off(lyrics),
                    lyrics,
                    leave(|cx| navigate(Destination::Settings(SettingsPage::Lyrics), cx)),
                    &theme,
                )
                .on_click(move |_, _, cx| {
                    Maple::global(cx)
                        .settings
                        .clone()
                        .update(cx, |settings, cx| settings.set_lyrics_enabled(!lyrics, cx));
                }),
            ),
            Some(
                tile(
                    "account-tile-output",
                    "icons/speaker.svg",
                    output,
                    t!("settings-output-device"),
                    false,
                    leave(|cx| navigate(Destination::Settings(SettingsPage::Sound), cx)),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Sound), cx)
                })),
            ),
            together.then(|| {
                tile(
                    "account-tile-sessions",
                    "icons/users-round-collaboration.svg",
                    t!("player-sessions"),
                    t!("account-listen-together"),
                    false,
                    leave(|cx| navigate(Destination::Settings(SettingsPage::Sessions), cx)),
                    &theme,
                )
                .on_click(move |_, window, cx| {
                    sessions.close();
                    window.dispatch_action(Box::new(ShowMembers), cx)
                })
            }),
        ];
        let tiles = div()
            .grid()
            .grid_cols(2)
            .gap(TILE_GAP)
            .children(tiles.into_iter().flatten());
        let footer = div()
            .flex()
            .gap(TILE_GAP)
            .child(
                footer_button(
                    "account-settings-row",
                    "icons/settings.svg",
                    t!("account-all-settings"),
                    &theme,
                )
                .on_click(leave(open_settings)),
            )
            .child(
                footer_button(
                    "account-about",
                    "icons/info.svg",
                    t!("settings-page-about"),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::About), cx)
                })),
            );
        let right = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(TILE_GAP)
            .child(tiles)
            .child(footer);

        let centre = div().flex().gap(GAP).child(left).child(right);
        let menu = Menu::new("account-menu")
            .name(t!("tool-account"))
            .w(WIDTH)
            .roomy(GAP, CARD + GAP)
            .header(centre);

        Picker::icon("account", popovers, "icons/circle-user-round.svg")
            .avatar(avatar.map(SharedString::from))
            .tooltip("tool-account")
            .menu(menu)
    }
}

/// The fill of a card in the control centre, and of a tile that is off.
fn card(theme: &Theme) -> gpui::Hsla {
    theme.secondary_hover
}

/// A clickable row of the left column, named for screen readers by `label`.
fn row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    let hover = theme.secondary_hover;
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label.into())
        .flex()
        .items_center()
        .gap_3()
        .h(ROW)
        .px(ROW_PAD)
        .rounded(CARD)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
}

/// A page row: an icon and a label.
fn page_row(
    id: &'static str,
    icon: &'static str,
    label: SharedString,
    theme: &Theme,
) -> Stateful<Div> {
    row(id, label.clone(), theme)
        .child(glyph(icon, theme.popover_foreground, theme))
        .child(div().truncate().child(label))
}

/// A quick-settings tile: its icon above its value and what it sets, taking the accent while it
/// is `on`. Under the pointer it shows a chevron that `open`s the tile's own page of Settings,
/// while a click anywhere else on it acts.
fn tile(
    id: &'static str,
    icon: &'static str,
    value: SharedString,
    detail: SharedString,
    on: bool,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> Stateful<Div> {
    let fill = match on {
        true => theme.primary.opacity(ON_TINT),
        false => card(theme),
    };
    let hover = match on {
        true => theme.primary.opacity(ON_TINT * 1.5),
        false => theme.secondary_active,
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(format!("{detail}: {value}")))
        .when(on, |this| this.aria_toggled(gpui::accesskit::Toggled::True))
        .flex()
        .flex_col()
        .justify_between()
        .h(TILE)
        .p(TILE_PAD)
        .rounded(CARD)
        .bg(fill)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .group(id)
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .child(glyph(icon, theme.popover_foreground, theme))
                .child(
                    div()
                        .opacity(0.)
                        .group_hover(id, |this| this.opacity(1.))
                        // the tile's own click waits for a press that started on it
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            ui::Button::new(SharedString::from(format!("{id}-open")))
                                .ghost()
                                .small()
                                .icon("icons/chevron-right.svg")
                                .tooltip("account-open-settings")
                                .size(TILE_OPEN)
                                .px_0()
                                .mt(-TILE_OPEN_PULL)
                                .mr(-TILE_OPEN_PULL)
                                .on_click(open),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
                .child(muted(detail, theme)),
        )
}

/// One of the two wide buttons under the tiles.
fn footer_button(
    id: &'static str,
    icon: &'static str,
    label: SharedString,
    theme: &Theme,
) -> Stateful<Div> {
    row(id, label.clone(), theme)
        .flex_1()
        .justify_center()
        .gap_2()
        .bg(card(theme))
        .child(glyph(icon, theme.popover_foreground, theme))
        .child(label)
}

/// An icon at the body text's size.
fn glyph(path: &'static str, color: gpui::Hsla, theme: &Theme) -> impl IntoElement {
    svg()
        .path(icons::path(path))
        .flex_none()
        .size(theme.text(Text::Body))
        .text_color(color)
}

/// A profile picture, or the initials of `name` when there is none.
fn picture(url: Option<&str>, name: &str, size: Pixels) -> AnyElement {
    match url {
        Some(url) => Avatar::new(Some(url.to_owned()))
            .size(size)
            .into_any_element(),
        None => Initials::new(name.to_owned(), size).into_any_element(),
    }
}

/// The small pill that says Premium (filled with the accent) or Free (muted).
fn pill(premium: bool, theme: &Theme) -> impl IntoElement {
    let (label, fill, text) = match premium {
        true => (
            t!("settings-profile-premium"),
            theme.primary,
            theme.primary_foreground,
        ),
        false => (
            t!("settings-profile-free"),
            theme.muted,
            theme.muted_foreground,
        ),
    };
    div()
        .flex_none()
        .w_auto()
        .self_start()
        .px_2()
        .rounded_full()
        .text_size(theme.text(Text::Small))
        .bg(fill)
        .text_color(text)
        .child(label)
}

/// Muted small text, for a subtitle.
fn muted(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .truncate()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .child(text.into())
}

/// Signs the active account out, once the confirmation is answered.
fn sign_out_now(cx: &mut App) {
    Maple::global(cx).session.clone().update(cx, |session, cx| {
        let active = session.providers().find(|info| info.active);
        if let Some(info) = active {
            session.forget(info.slug, cx);
        }
    });
}
