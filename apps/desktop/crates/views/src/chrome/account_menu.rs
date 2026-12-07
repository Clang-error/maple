//! The title bar's account menu: one column with who is signed in on top, the quick settings
//! (player style, theme, equalizer, lyrics, output, sessions) as rows that show their value, the
//! pages tied to the account, and the way into Settings.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Div, FontWeight, Pixels, SharedString, Stateful, Window};
use gpui::{div, px, svg};
use i18n::t;
use input::ShowMembers;
use music::StoredAccount;
use router::{Destination, SettingsPage, navigate, open_settings};
use state::{Maple, PlayerStyle, SessionState};
use ui::{
    ActiveTheme as _, Avatar, Initials, Kbd, Menu, Picker, Popovers, Separator, Text, Theme,
    ThemeKind,
};

use crate::shared::confirm::{Confirm, Kind};

/// The panel's measures. Every gap, and the panel's padding, is `GAP`; the rows inside round to
/// `CARD`, so the panel rounds to `CARD + GAP` and the corners nest.
const GAP: Pixels = px(8.);
const CARD: Pixels = px(8.);
const WIDTH: Pixels = px(320.);
/// The height of a row, of an account row with its second line, and a row's side padding.
const ROW: Pixels = px(32.);
const ACCOUNT_ROW: Pixels = px(40.);
const ROW_PAD: Pixels = px(12.);
/// The chevron a setting row ends in, and how far it reaches into the row's padding.
const OPEN: Pixels = px(24.);
const OPEN_PULL: Pixels = px(6.);
/// The profile pictures: yours at the top, another account's in its row.
const AVATAR: Pixels = px(40.);
const ROW_AVATAR: Pixels = px(24.);
/// How many lines a long account name wraps onto before it is cut.
const NAME_LINES: usize = 2;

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
            .px(ROW_PAD)
            .py_1()
            .child(picture(avatar.as_deref(), &name, AVATAR))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .overflow_hidden()
                            .line_clamp(NAME_LINES)
                            .text_ellipsis()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .children(badge.map(|premium| {
                        muted(
                            match premium {
                                true => t!("settings-profile-premium"),
                                false => t!("settings-profile-free"),
                            },
                            &theme,
                        )
                    })),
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

        let sessions = popovers.clone();
        let on_off = |on: bool| match on {
            true => t!("account-on"),
            false => t!("account-off"),
        };
        let page = |page: SettingsPage| leave_to(popovers, page);
        let settings_rows = [
            Some(
                setting(
                    "account-tile-style",
                    "icons/moon.svg",
                    t!("settings-player-style"),
                    match style {
                        PlayerStyle::YouTubeMusic => t!("settings-player-style-youtube-music"),
                        PlayerStyle::Quiet => t!("settings-player-style-quiet"),
                    },
                    page(SettingsPage::PlayerBar),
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
                setting(
                    "account-tile-theme",
                    "icons/palette.svg",
                    t!("account-theme"),
                    current_theme,
                    page(SettingsPage::Appearance),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Appearance), cx)
                })),
            ),
            Some(
                setting(
                    "account-tile-equalizer",
                    "icons/sliders-horizontal.svg",
                    t!("settings-equalizer"),
                    on_off(equalizer),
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
                setting(
                    "account-tile-lyrics",
                    "icons/mic-vocal.svg",
                    t!("player-tab-lyrics"),
                    on_off(lyrics),
                    page(SettingsPage::Lyrics),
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
                setting(
                    "account-tile-output",
                    "icons/speaker.svg",
                    t!("settings-output-device"),
                    output,
                    page(SettingsPage::Sound),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::Sound), cx)
                })),
            ),
            together.then(|| {
                setting(
                    "account-tile-sessions",
                    "icons/users-round-collaboration.svg",
                    t!("player-sessions"),
                    t!("account-listen-together"),
                    page(SettingsPage::Sessions),
                    &theme,
                )
                .on_click(move |_, window, cx| {
                    sessions.close();
                    window.dispatch_action(Box::new(ShowMembers), cx)
                })
            }),
        ];

        let open_settings_keys = input::shortcut("open-settings")
            .and_then(|shortcut| shortcut.keys(settings.keybinds()).into_iter().next());
        let footer = div()
            .flex()
            .flex_col()
            .child(
                page_row(
                    "account-settings-row",
                    "icons/settings.svg",
                    t!("account-all-settings"),
                    &theme,
                )
                // The label stays by its icon and the keys sit at the far end.
                .when_some(open_settings_keys, |this, keys| {
                    this.child(div().flex_1())
                        .child(Kbd::new(keys).spoken("account-settings-keys"))
                })
                .on_click(leave(open_settings)),
            )
            .child(
                page_row(
                    "account-about",
                    "icons/info.svg",
                    t!("settings-page-about"),
                    &theme,
                )
                .on_click(leave(|cx| {
                    navigate(Destination::Settings(SettingsPage::About), cx)
                })),
            );

        let column = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(me)
            .child(Separator::horizontal())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(settings_rows.into_iter().flatten()),
            )
            .child(Separator::horizontal())
            .child(div().flex().flex_col().child(pages).children(switch))
            .child(Separator::horizontal())
            .child(footer);
        let menu = Menu::new("account-menu")
            .name(t!("tool-account"))
            .w(WIDTH)
            .roomy(GAP, CARD + GAP)
            .header(column);

        Picker::icon("account", popovers, "icons/circle-user-round.svg")
            .avatar(avatar.map(SharedString::from))
            .tooltip("tool-account")
            .menu(menu)
    }
}

/// A clickable row of the menu, named for screen readers by `label`.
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

/// A quick-setting row: its icon and `label`, the current `value` right-aligned in muted text,
/// and a chevron that `open`s the setting's own page. A click anywhere else on the row acts.
fn setting(
    id: &'static str,
    icon: &'static str,
    label: SharedString,
    value: SharedString,
    open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: &Theme,
) -> Stateful<Div> {
    row(id, format!("{label}: {value}"), theme)
        .child(glyph(icon, theme.popover_foreground, theme))
        .child(div().flex_none().child(label))
        .child(muted(value, theme).flex_1().min_w_0().text_right())
        // the row's own click waits for a press that started on it
        .child(
            div()
                .flex_none()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    ui::Button::new(SharedString::from(format!("{id}-open")))
                        .ghost()
                        .small()
                        .icon("icons/chevron-right.svg")
                        .tooltip("account-open-settings")
                        .size(OPEN)
                        .px_0()
                        .mr(-OPEN_PULL)
                        .on_click(open),
                ),
        )
}

/// A click handler that closes the menu and opens `page` of Settings.
fn leave_to(
    popovers: &Popovers,
    page: SettingsPage,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let popover = popovers.clone();
    move |_, _, cx| {
        popover.close();
        navigate(Destination::Settings(page), cx)
    }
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
