use std::path::Path;
use std::time::{Duration, Instant};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, FontWeight, SharedString, Window, div, px};
use i18n::t;
use music::folders::FolderSelection;
use music::{AccountChoices, SignIn, StoredAccount};
use state::{LocalFolder, Maple, Outcome, Scan, SessionState, Toasts};
use ui::{
    ActiveTheme as _, ArrowRing, Avatar, Button, Initials, Menu, MenuItem, Modal, Popover,
    Skeleton, Spinner, Text,
};

use super::{Group, SettingsView, Slot};
use crate::shared::confirm::{Confirm, Kind};
use crate::shared::device_code::device_code;
use crate::shared::popups::{AccountPicker, CookiePrompt};
use crate::shared::text;

/// How many buttons tall the sign-in choice stands, however few it lists.
const CHOICES: f32 = 3.;
/// The key of the Add account button's popover among the page's popovers.
const ADD_ACCOUNT: &str = "add-account";
/// How wide the account card's picture draws.
const PICTURE: gpui::Pixels = px(64.);
const ROW_PICTURE: gpui::Pixels = px(32.);
/// A folder tile's badge and its icon, the empty card's larger ones, and the empty card's text
/// width.
const FOLDER_BADGE: gpui::Pixels = px(40.);
const FOLDER_ICON: gpui::Pixels = px(20.);
const EMPTY_BADGE: gpui::Pixels = px(56.);
const EMPTY_ICON: gpui::Pixels = px(26.);
const EMPTY_TEXT: gpui::Pixels = px(340.);
/// How strongly the empty card's badge takes the accent.
const EMPTY_TINT: f32 = 0.18;
/// How long a folder's check shows once its part of a scan is done, and the last stretch of
/// that in which it fades out.
const CHECKED: Duration = Duration::from_millis(2000);
const CHECK_FADE: Duration = Duration::from_millis(500);
/// The check's size, a button icon's.
const FOLDER_CHECK: gpui::Pixels = px(16.);

/// A folder's part of the running scan, before its ⋯ button: the spinner while the scan still
/// walks it, then how far its songs are read as a percent and a ring, and a check that fades out
/// once it is done.
#[derive(IntoElement)]
struct FolderScan {
    id: SharedString,
    /// `None` while the scan does not cover the folder; inside, its percent once it has a total.
    progress: Option<Option<u8>>,
}

/// What a folder's mark remembers between frames: whether it was seen scanning, and when its
/// part of the scan ended.
#[derive(Default)]
struct Scanned {
    seen: bool,
    finished: Option<Instant>,
}

/// Which sign-in methods the account card offers. Anonymous never appears there, and a stored
/// account is asked for nothing.
fn offered(method: &SignIn, stored: bool) -> bool {
    match method {
        SignIn::Default | SignIn::Secret => !stored,
        SignIn::Anonymous | SignIn::Channel | SignIn::Path(_) => false,
    }
}

impl SettingsView {
    /// The Account page: the YouTube Music card above, then the music folders on this computer.
    pub(super) fn accounts_groups(&self) -> Vec<Group> {
        vec![Group::new("nav-local").cards(Slot::Folders)]
    }

    /// The YouTube Music account card: the picture and name of whoever is signed in with their
    /// Premium or Free badge, and the buttons to switch account, sign out, sign in as a guest
    /// would, or paste cookies by hand. A sign-in in flight shows Cancel in their place.
    pub(super) fn profile(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let session = self.session.read(cx);
        let provider = session
            .providers()
            .find(|info| info.active)
            .or_else(|| session.providers().next());
        let waiting = provider.as_ref().is_some_and(|info| info.pending);
        let error = provider.as_ref().and_then(|info| info.error.clone());
        let pending = session.is_pending();
        let (name, detail, picture) = match session.state() {
            SessionState::SignedIn(profile) if session.authenticated() => (
                profile.display_name.clone().into(),
                t!("settings-profile-signed-in"),
                match &profile.avatar {
                    Some(avatar) => Avatar::new(Some(avatar.clone()))
                        .size(PICTURE)
                        .into_any_element(),
                    None => Initials::new(profile.display_name.clone(), PICTURE).into_any_element(),
                },
            ),
            SessionState::SignedIn(_) | SessionState::SignedOut => (
                t!("login-guest-title"),
                t!("settings-profile-guest"),
                Initials::new(t!("login-guest-title"), PICTURE).into_any_element(),
            ),
            _ => (
                SharedString::default(),
                SharedString::default(),
                Skeleton::new().size(PICTURE).circle().into_any_element(),
            ),
        };
        let signed_in = session.authenticated();
        let badge = match (signed_in, session.premium()) {
            (true, Some(true)) => Some((t!("settings-profile-premium"), true)),
            (true, Some(false)) => Some((t!("settings-profile-free"), false)),
            _ => None,
        };

        let slug = provider.as_ref().map(|info| info.slug);
        let others = slug
            .map(|slug| self.other_accounts(slug, cx))
            .unwrap_or_default();
        // the profile, the other accounts, then Add account while no sign-in is in flight
        let adds = provider.is_some() && !waiting;
        let count = 1 + others.len() + usize::from(adds);
        let buttons = provider.map(|info| {
            let (slug, label, options, web_sign_in) =
                (info.slug, info.name, info.options, info.web_sign_in);
            let mut buttons: Vec<AnyElement> = Vec::new();
            match (waiting, signed_in) {
                (true, _) => buttons.push(self.cancel_button("account", cx)),
                (false, true) => {
                    buttons.push(
                        Button::new("account-switch")
                            .label(t!("settings-switch-account"))
                            .icon("icons/arrow-right-left.svg")
                            .small()
                            .tonal()
                            .disabled(pending)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session
                                    .update(cx, |session, cx| session.switch_channel(slug, cx))
                            }))
                            .into_any_element(),
                    );
                    buttons.push(
                        Button::new("account-sign-out")
                            .label(t!("settings-sign-out"))
                            .icon("icons/log-out.svg")
                            .small()
                            .ghost()
                            .tint(theme.muted_foreground)
                            .disabled(pending)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.session
                                    .update(cx, |session, cx| session.forget(slug, cx));
                            }))
                            .into_any_element(),
                    );
                }
                (false, false) => {
                    let signin = options.clone();
                    buttons.push(
                        Button::new("account-sign-in")
                            .label(t!("settings-sign-in"))
                            .small()
                            .primary()
                            .disabled(pending)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.start_sign_in(slug, label, &signin, web_sign_in, cx)
                            }))
                            .into_any_element(),
                    )
                }
            }
            let add = (!waiting).then(|| {
                super::rows::tile_start(count - 1, count, cx);
                // a flex column keeps the row's reach out over the tile's padding
                Popover::new(ADD_ACCOUNT, self.popovers.clone())
                    .flex()
                    .flex_col()
                    .button(
                        super::rows::adding(
                            "account-add",
                            t!("settings-add-account"),
                            "icons/plus.svg",
                            cx,
                        )
                        .disabled(pending),
                    )
                    .menu(
                        Menu::new("account-add-menu")
                            .item(
                                MenuItem::new(
                                    "add-account-sign-in",
                                    t!("login-sign-in", provider = label),
                                )
                                .icon("icons/youtubemusic-light.svg")
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.popovers.close();
                                        this.sign_in_directly(
                                            slug,
                                            label,
                                            &options,
                                            web_sign_in,
                                            cx,
                                        )
                                    },
                                )),
                            )
                            .item(
                                MenuItem::new("add-account-cookies", t!("login-connect-cookies"))
                                    .icon("icons/clipboard-paste.svg")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.popovers.close();
                                        this.start_manual(slug, label, cx)
                                    })),
                            ),
                    )
                    .into_any_element()
            });
            let row = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(buttons);
            (row, add)
        });
        let (buttons, add) = match buttons {
            Some((row, add)) => (Some(row), add),
            None => (None, None),
        };
        let card = div()
            .id("settings-account-card")
            .role(Role::Group)
            .aria_label(t!("settings-group-account"))
            .flex()
            .items_center()
            .gap_4()
            .child(div().flex_none().child(picture))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(match name.is_empty() {
                                true => Skeleton::new().w(px(140.)).h(px(14.)).into_any_element(),
                                false => ui::spoken("settings-profile-name", name)
                                    .text_size(theme.text(Text::Large))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .into_any_element(),
                            })
                            .children(
                                badge.map(|(label, premium)| badge_pill(label, premium, &theme)),
                            )
                            .children(signed_in.then(|| {
                                ui::spoken("settings-account-active", t!("settings-account-active"))
                                    .flex_none()
                                    .px_2()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(theme.border)
                                    .text_size(theme.text(Text::Small))
                                    .text_color(theme.muted_foreground)
                            })),
                    )
                    .child(
                        ui::spoken("settings-profile-account", detail)
                            .text_color(theme.muted_foreground)
                            .text_size(theme.text(Text::Small)),
                    )
                    .children(error.map(|error| {
                        ui::spoken(
                            "settings-account-error",
                            crate::shared::trouble::short(&error),
                        )
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.danger)
                    }))
                    .children(buttons.map(|buttons| div().mt_1().child(buttons))),
            );
        let mut tiles = vec![super::rows::surface(
            card.py_2(),
            &super::rows::tile_corners(0, count, cx),
            cx,
        )];
        tiles.extend(others.into_iter().enumerate().map(|(index, row)| {
            super::rows::surface(row, &super::rows::tile_corners(index + 1, count, cx), cx)
        }));
        tiles.extend(add.map(|add| super::rows::tile(add, cx)));
        super::rows::tiles_done(cx);
        super::rows::tiles(tiles)
            .id("settings-accounts")
            .role(Role::Group)
            .aria_label(t!("settings-group-account"))
    }

    /// The accounts under the active one, a tile each: each stored account that is not active
    /// with its picture, name, Premium or Free badge, a Switch to button and a menu to remove it.
    fn other_accounts(&self, slug: &'static str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = *cx.theme();
        let others: Vec<StoredAccount> = self
            .session
            .read(cx)
            .accounts(slug)
            .into_iter()
            .filter(|account| !account.active)
            .collect();
        let pending = self.session.read(cx).is_pending();
        let count = others.len();
        let rows = others.into_iter().enumerate().map(|(index, account)| {
            let id = account.id.clone();
            let key = self.account_key(&id);
            let switch_id = id.clone();
            let remove_id = id.clone();
            let name = SharedString::from(account.name.clone());
            let picture = match &account.avatar {
                Some(avatar) => Avatar::new(Some(avatar.clone()))
                    .size(ROW_PICTURE)
                    .into_any_element(),
                None => Initials::new(account.name.clone(), ROW_PICTURE).into_any_element(),
            };
            let badge = account.premium.map(|premium| match premium {
                true => (t!("settings-profile-premium"), true),
                false => (t!("settings-profile-free"), false),
            });
            div()
                .id(SharedString::from(format!("account-row-{id}")))
                .role(Role::ListItem)
                .aria_label(name.clone())
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .flex()
                .items_center()
                .gap_3()
                .h(theme.metrics.list_row)
                .child(div().flex_none().child(picture))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().truncate().child(name))
                        .children(account.detail.map(|detail| {
                            div()
                                .truncate()
                                .text_color(theme.muted_foreground)
                                .text_size(theme.text(Text::Small))
                                .child(SharedString::from(detail))
                        })),
                )
                .children(badge.map(|(label, premium)| badge_pill(label, premium, &theme)))
                .child(
                    Button::new(SharedString::from(format!("account-switch-to-{id}")))
                        .label(t!("settings-switch-to"))
                        .icon("icons/arrow-right-left.svg")
                        .small()
                        .tonal()
                        .disabled(pending)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session.update(cx, |session, cx| {
                                session.switch_account(slug, &switch_id, cx)
                            })
                        })),
                )
                .child(
                    Popover::new(key, self.popovers.clone())
                        .button(
                            Button::new(SharedString::from(format!("account-more-{id}")))
                                .ghost()
                                .icon("icons/ellipsis-vertical.svg")
                                .size_8()
                                .px_0()
                                .tooltip("settings-account-more")
                                .tint(theme.muted_foreground),
                        )
                        .menu(
                            Menu::new(SharedString::from(format!("account-menu-{id}"))).item(
                                MenuItem::new("account-remove", t!("settings-account-remove"))
                                    .icon("icons/trash-2.svg")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.popovers.close();
                                        this.session.update(cx, |session, cx| {
                                            session.remove_account(slug, &remove_id, cx)
                                        })
                                    })),
                            ),
                        ),
                )
                .into_any_element()
        });
        rows.collect()
    }

    /// A popover key for one account menu. Keys are static, so each account id is leaked once
    /// and remembered; the set is as small as the user's account list.
    fn account_key(&self, id: &str) -> &'static str {
        self.account_keys
            .borrow_mut()
            .entry(id.to_string())
            .or_insert_with(|| Box::leak(format!("account-menu-{id}").into_boxed_str()))
    }

    /// The music folders: one tile per watched folder with its path and song count and a menu
    /// to open, rescan or remove it, then Add folder as the group's last tile with how the scan
    /// is going. With no folders yet, a card says what the folders are for instead.
    pub(super) fn folders(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let folders = self.session.read(cx).local_folders();
        let add = cx.listener(|this, _, _, cx| this.add_folder(cx));
        if folders.is_empty() {
            return div()
                .id("local-folders-empty")
                .role(Role::Group)
                .aria_label(t!("settings-local-empty-title"))
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .p_6()
                .rounded(ui::corners(theme.radius))
                .bg(theme.muted)
                .text_center()
                .child(
                    div()
                        .size(EMPTY_BADGE)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(ui::corners(theme.radius))
                        .bg(theme.primary.opacity(EMPTY_TINT))
                        .text_color(theme.primary)
                        .child(
                            gpui::svg()
                                .path(icons::path("icons/folder-open.svg"))
                                .size(EMPTY_ICON)
                                .text_color(theme.primary),
                        ),
                )
                .child(
                    div()
                        .mt_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("settings-local-empty-title")),
                )
                .child(
                    div()
                        .max_w(EMPTY_TEXT)
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground)
                        .child(t!("settings-local-empty")),
                )
                .child(
                    Button::new("add-local-folder")
                        .label(t!("settings-add-folder"))
                        .icon("icons/folder-plus.svg")
                        .primary()
                        .mt_2()
                        .on_click(add),
                )
                .into_any_element();
        }

        let scan = Scan::global(cx).read(cx);
        let scanning = scan.progress();
        // Until the walk is over there is no total to be a fraction of, and on a network share
        // that is the longest part, so it says so rather than showing nothing.
        let note = match (scanning, scan.done()) {
            (Some(progress), _) => Some(match progress.percent() {
                Some(percent) => t!("unit-percent", value = percent),
                None => t!("settings-scan-walking"),
            }),
            (None, Some(took)) => Some(t!("settings-scan-done", seconds = text::lapsed(took))),
            (None, None) => None,
        };

        let busy = scanning.is_some();
        let count = folders.len() + 1;
        let mut tiles = folders
            .into_iter()
            .enumerate()
            .map(|(index, folder)| {
                let tile = super::rows::tile_corners(index, count, cx);
                let row = self.local_folder_item((index, count - 1), folder, busy, cx);
                super::rows::surface(row, &tile, cx)
            })
            .collect::<Vec<_>>();
        super::rows::tile_start(count - 1, count, cx);
        let row = div()
            .relative()
            .flex()
            .items_center()
            .child(
                div().flex_1().child(
                    super::rows::adding(
                        "add-local-folder",
                        t!("settings-add-folder"),
                        "icons/folder-plus.svg",
                        cx,
                    )
                    .on_click(add),
                ),
            )
            .children(note.map(|note| {
                ui::spoken("local-folders-scan", note)
                    .flex_none()
                    .text_color(theme.muted_foreground)
                    .text_size(theme.text(Text::Label))
            }));
        tiles.push(super::rows::tile(row, cx));
        super::rows::tiles_done(cx);
        super::rows::tiles(tiles)
            .id("local-folders")
            .role(Role::List)
            .aria_label(t!("settings-music-folders"))
            .into_any_element()
    }

    /// One watched folder, placed by its index and the list's length: its icon, its path over
    /// how many songs it holds and which subfolders count, and a menu that opens it in the file
    /// manager, scans it again or stops watching it.
    fn local_folder_item(
        &self,
        (index, count): (usize, usize),
        folder: LocalFolder,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let path = folder.path.display().to_string();
        let detail = match (&folder.selection, folder.songs) {
            (FolderSelection::Only(only), Some(songs)) => Some(t!(
                "settings-folder-songs-only",
                songs = songs,
                folders = only.len()
            )),
            (FolderSelection::Only(only), None) => {
                Some(t!("settings-folder-only", folders = only.len()))
            }
            (FolderSelection::Whole, Some(songs)) => {
                Some(t!("settings-folder-songs", songs = songs))
            }
            (FolderSelection::Whole, None) => None,
        };
        let progress = Scan::global(cx)
            .read(cx)
            .folder(&folder.path)
            .map(|progress| progress.percent());
        let key = self.account_key(&format!("folder-{path}"));
        let open_path = path.clone();
        let rescan = folder.path.clone();
        let remove = folder.path;

        div()
            .id(SharedString::from(format!("local-folder-item-{path}")))
            .role(Role::ListItem)
            .aria_label(path.clone())
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .flex()
            .items_center()
            .gap_3()
            .min_h(theme.metrics.list_row)
            .py_1()
            .child(
                div()
                    .flex_none()
                    .size(FOLDER_BADGE)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(ui::corners(theme.radius))
                    .bg(theme.secondary)
                    .child(
                        gpui::svg()
                            .path(icons::path("icons/folder-open.svg"))
                            .size(FOLDER_ICON)
                            .text_color(theme.primary),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(SharedString::from(path.clone())),
                    )
                    .children(detail.map(|detail| {
                        ui::spoken(
                            SharedString::from(format!("local-folder-songs-{path}")),
                            detail,
                        )
                        .truncate()
                        .text_color(theme.muted_foreground)
                        .text_size(theme.text(Text::Small))
                    })),
            )
            .child(FolderScan {
                id: SharedString::from(format!("local-folder-scan-{path}")),
                progress,
            })
            .child(
                Popover::new(key, self.popovers.clone())
                    .button(
                        Button::new(SharedString::from(format!("local-folder-more-{path}")))
                            .ghost()
                            .icon("icons/ellipsis-vertical.svg")
                            .size_8()
                            .px_0()
                            .tooltip("settings-folder-more")
                            .tint(theme.muted_foreground),
                    )
                    .menu(
                        Menu::new(SharedString::from(format!("local-folder-menu-{path}")))
                            .item(
                                MenuItem::new("local-folder-open", t!("settings-open-folder"))
                                    .icon("icons/folder-open.svg")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.popovers.close();
                                        if let Err(error) = open::that_detached(&open_path) {
                                            log::warn!(
                                                "settings: cannot open {open_path}: {error}"
                                            );
                                            Toasts::about(
                                                Outcome::Failed,
                                                "toast-open-failed",
                                                open_path.clone(),
                                                cx,
                                            );
                                        }
                                    })),
                            )
                            .item(
                                MenuItem::new("local-folder-rescan", t!("settings-rescan"))
                                    .icon("icons/rotate-cw.svg")
                                    .map(|item| match busy {
                                        true => item.disabled(),
                                        false => item,
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.popovers.close();
                                        this.rescan_local_folder(&rescan, cx)
                                    })),
                            )
                            .item(
                                MenuItem::new("local-folder-remove", t!("settings-remove-folder"))
                                    .icon("icons/trash-2.svg")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.popovers.close();
                                        let root = remove.clone();
                                        let name = root.display().to_string();
                                        Confirm::ask(
                                            Kind::RemoveLocalFolder(name.into()),
                                            move |cx| {
                                                Maple::global(cx).library.clone().update(
                                                    cx,
                                                    |library, cx| {
                                                        library.remove_local_folder(root, cx)
                                                    },
                                                )
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn rescan_local_folder(&mut self, root: &Path, cx: &mut Context<Self>) {
        Scan::global(cx).update(cx, |scan, _| scan.asked());
        self.session
            .update(cx, |session, cx| session.rescan_local_folder(root, cx));
    }

    /// The button that stops a sign-in in flight.
    fn cancel_button(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        Button::new(SharedString::from(format!("cancel-{id}")))
            .label(t!("common-cancel"))
            .small()
            .tonal()
            .on_click(cx.listener(|this, _, _, cx| this.abandon(cx)))
            .into_any_element()
    }

    /// Starts a sign-in the way the provider asks for it. One method goes straight through,
    /// anything with a choice to make puts
    /// the choice up in a dialog.
    pub(super) fn start_sign_in(
        &mut self,
        slug: &'static str,
        provider: &'static str,
        options: &[SignIn],
        web_sign_in: bool,
        cx: &mut Context<Self>,
    ) {
        let methods: Vec<&SignIn> = options
            .iter()
            .filter(|option| offered(option, false))
            .collect();
        let buttons: usize = methods
            .iter()
            .map(|method| method_count(method, web_sign_in))
            .sum();
        match methods.as_slice() {
            [SignIn::Secret] if buttons == 1 => self.start_manual(slug, provider, cx),
            [method] if buttons == 1 => {
                let method = (*method).clone();
                self.session
                    .update(cx, |session, cx| session.sign_in(slug, method, cx));
            }
            [] => {}
            _ => {
                self.sign_in_for = Some((slug, provider));
                cx.notify();
            }
        }
    }

    /// Starts the sign-in the Add account menu names, with no chooser after it: the menu
    /// already offers pasting cookies beside it. The first method that can run on its own
    /// goes, and pasting is the fallback when none can.
    fn sign_in_directly(
        &mut self,
        slug: &'static str,
        provider: &'static str,
        options: &[SignIn],
        web_sign_in: bool,
        cx: &mut Context<Self>,
    ) {
        let method = options.iter().find(|method| {
            offered(method, false) && (!matches!(method, SignIn::Secret) || web_sign_in)
        });
        let Some(method) = method.cloned() else {
            self.start_manual(slug, provider, cx);
            return;
        };
        self.sign_in_running = true;
        self.session
            .update(cx, |session, cx| session.sign_in(slug, method, cx));
    }

    /// Closes the dialog that is up, topmost first, the way clicking outside it does. A
    /// prompt a sign-in raised takes the sign-in down with it. Returns false when no dialog
    /// was up.
    pub(super) fn close_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        if self.close_wizard(cx) || self.close_cache_place(cx) {
            return true;
        }
        if self.deleting_theme.is_some() {
            self.close_theme_delete(cx);
            return true;
        }
        if self.scrobble_prompt.is_some() {
            self.close_scrobble(cx);
            return true;
        }
        let prompted = matches!(
            self.session.read(cx).state(),
            SessionState::Authorizing(Some(_))
        );
        if prompted {
            self.abandon(cx);
            return true;
        }
        if self.sign_in_for.is_some() {
            self.close_sign_in(cx);
            return true;
        }
        false
    }

    pub(super) fn close_sign_in(&mut self, cx: &mut Context<Self>) {
        self.sign_in_for = None;
        self.sign_in_running = false;
        cx.notify();
    }

    /// The choice of sign-in methods, for a provider that has more than one. The buttons are
    /// the same ones the card used to carry.
    pub(super) fn sign_in_prompt(
        &self,
        slug: &'static str,
        provider: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let pending = self.session.read(cx).is_pending();
        let options = self
            .session
            .read(cx)
            .providers()
            .find(|info| info.slug == slug)
            .map(|info| info.options)
            .unwrap_or_default();
        let web_sign_in = self
            .session
            .read(cx)
            .providers()
            .find(|info| info.slug == slug)
            .is_some_and(|info| info.web_sign_in);
        let buttons = options
            .into_iter()
            .filter(|option| offered(option, false))
            .flat_map(|method| {
                self.method_buttons(slug, provider, method, web_sign_in, pending, cx)
            });

        Modal::new(
            "settings-sign-in-prompt",
            t!("login-choose-title", provider = provider),
        )
        .w(px(420.))
        .close_button()
        .detail(t!("login-choose-detail", provider = provider))
        .child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap_3()
                .w_full()
                .min_h(theme.metrics.control * CHOICES)
                .children(buttons.map(|button| div().w_full().child(button))),
        )
        .on_dismiss(cx.listener(|this, _, _, cx| this.close_sign_in(cx)))
    }

    pub(super) fn abandon(&mut self, cx: &mut Context<Self>) {
        self.clear_secret(cx);
        self.session
            .update(cx, |session, cx| session.cancel_sign_in(cx));
    }

    pub(super) fn start_manual(
        &mut self,
        slug: &'static str,
        provider: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.manual_secret = Some((slug, provider));
        let hint = CookiePrompt::hint();
        self.secret.update(cx, |input, cx| input.set_hint(hint, cx));
        self.session
            .update(cx, |session, cx| session.sign_in_with_cookies(slug, cx));
    }

    pub(super) fn clear_secret(&mut self, cx: &mut Context<Self>) {
        self.manual_secret = None;
        self.secret.update(cx, |input, cx| input.set_text("", cx));
    }

    pub(super) fn submit_secret(&mut self, cx: &mut Context<Self>) {
        let text = self.secret.read(cx).text().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.clear_secret(cx);
        self.session
            .update(cx, |session, cx| session.submit_input(text, cx));
    }

    /// The code a device sign-in is waiting on. Closing the dialog cancels the sign-in.
    pub(super) fn code_prompt(
        &self,
        code: String,
        url: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        Modal::new("settings-code-prompt", t!("login-device-code", url = &url))
            .w(px(420.))
            .close_button()
            .detail(t!("login-authorizing"))
            .child(device_code(code, cx))
            .action(
                Button::new("settings-cancel-code")
                    .ghost()
                    .label(t!("common-cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.abandon(cx))),
            )
            .on_dismiss(cx.listener(|this, _, _, cx| this.abandon(cx)))
    }

    pub(super) fn secret_prompt(
        &self,
        provider: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        CookiePrompt::new(provider, self.secret.clone())
            .on_submit(cx.listener(|this, _, _, cx| this.submit_secret(cx)))
            .on_cancel(cx.listener(|this, _, _, cx| this.abandon(cx)))
    }

    /// The buttons that start one sign-in method. A cookie sign-in yields the browser window
    /// only where a backend can draw one, and always the manual paste beside it.
    pub(super) fn method_buttons(
        &self,
        slug: &'static str,
        provider: &'static str,
        method: SignIn,
        web_sign_in: bool,
        pending: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut buttons = Vec::new();
        let manual = matches!(method, SignIn::Secret);
        if !manual || web_sign_in {
            buttons.push(
                self.method_button(slug, provider, method, pending, cx)
                    .into_any_element(),
            );
        }
        if manual {
            buttons.push(
                Button::new(SharedString::from(format!("connect-{slug}-cookies-manual")))
                    .label(t!("login-connect-cookies"))
                    .secondary()
                    .disabled(pending)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sign_in_running = true;
                        this.start_manual(slug, provider, cx);
                    }))
                    .into_any_element(),
            );
        }
        buttons
    }

    pub(super) fn method_button(
        &self,
        slug: &'static str,
        provider: &'static str,
        method: SignIn,
        pending: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let (id, label) = match &method {
            SignIn::Default => (
                format!("connect-{slug}"),
                t!("login-sign-in", provider = provider),
            ),
            SignIn::Anonymous => (format!("connect-{slug}-guest"), t!("login-guest-use")),
            SignIn::Secret => (
                format!("connect-{slug}-cookies"),
                t!("login-sign-in", provider = provider),
            ),
            SignIn::Channel | SignIn::Path(_) => (
                format!("connect-{slug}-path"),
                t!("login-sign-in", provider = provider),
            ),
        };

        Button::new(SharedString::from(id))
            .label(label)
            .primary()
            .disabled(pending)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sign_in_running = true;
                let method = method.clone();
                this.session
                    .update(cx, |session, cx| session.sign_in(slug, method, cx));
            }))
    }

    pub(super) fn account_modal(
        &self,
        accounts: AccountChoices,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        AccountPicker::new(accounts)
            .on_pick(cx.listener(|this, id: &SharedString, _, cx| {
                let id = id.to_string();
                this.session
                    .update(cx, |session, cx| session.submit_input(id, cx));
            }))
            .on_cancel(cx.listener(|this, _, _, cx| {
                this.session
                    .update(cx, |session, cx| session.cancel_sign_in(cx));
            }))
    }
}

/// How many buttons one sign-in method draws: the method itself, and the manual paste beside
/// a cookie one. A provider that draws exactly one never opens the choice dialog.
pub(super) fn method_count(method: &SignIn, web_sign_in: bool) -> usize {
    let manual = matches!(method, SignIn::Secret);
    usize::from(!manual || web_sign_in) + usize::from(manual)
}

/// The small pill that says Premium (filled with the accent) or Free (muted).
fn badge_pill(label: SharedString, premium: bool, theme: &ui::Theme) -> impl IntoElement {
    ui::spoken("settings-profile-badge", label)
        .flex_none()
        .px_2()
        .rounded_full()
        .text_size(theme.text(Text::Small))
        .map(|pill| match premium {
            true => pill.bg(theme.primary).text_color(theme.primary_foreground),
            false => pill.bg(theme.muted).text_color(theme.muted_foreground),
        })
}

impl RenderOnce for FolderScan {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let state = window.use_keyed_state(
            SharedString::from(format!("{}-scanned", self.id)),
            cx,
            |_, _| Scanned::default(),
        );
        // a folder whose songs are all read is done, though the scan still runs for the others
        let running = self.progress.filter(|percent| *percent != Some(100));
        let finished = state.update(cx, |state, _| {
            match running {
                Some(_) => {
                    state.seen = true;
                    state.finished = None;
                }
                None if state.seen && state.finished.is_none() => {
                    state.finished = Some(Instant::now())
                }
                None => {}
            }
            state.finished
        });
        let mark = div()
            .id(self.id.clone())
            .role(Role::ProgressIndicator)
            .flex()
            .flex_none()
            .items_center()
            .gap_2();

        match (running, finished) {
            (Some(None), _) => mark
                .aria_label(t!("settings-scan-walking"))
                .child(Spinner::new(SharedString::from(format!(
                    "{}-spinner",
                    self.id
                ))))
                .into_any_element(),
            (Some(Some(percent)), _) => mark
                .aria_label(t!("unit-percent", value = percent))
                .child(
                    div()
                        .text_size(theme.text(Text::Label))
                        .text_color(theme.muted_foreground)
                        .child(t!("unit-percent", value = percent)),
                )
                .child(
                    ArrowRing::new(
                        SharedString::from(format!("{}-ring", self.id)),
                        Some(f32::from(percent) / 100.),
                    )
                    .plain()
                    .color(theme.primary),
                )
                .into_any_element(),
            (None, Some(at)) if at.elapsed() < CHECKED => {
                let left = (CHECKED - at.elapsed()).as_secs_f32();
                window.request_animation_frame();
                mark.aria_label(t!("settings-folder-scanned"))
                    .opacity((left / CHECK_FADE.as_secs_f32()).min(1.))
                    .child(
                        gpui::svg()
                            .path(icons::path("icons/check.svg"))
                            .size(FOLDER_CHECK)
                            .text_color(theme.primary),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }
}
