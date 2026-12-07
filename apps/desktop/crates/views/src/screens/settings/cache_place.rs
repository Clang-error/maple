use std::path::{Path, PathBuf};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, PathPromptOptions, SharedString, Task, Window, div, px,
    relative, svg,
};
use i18n::t;
use music::vault::Vault;
use state::drives::{self, Drive};
use ui::{ActiveTheme as _, Button, Modal, OptionCard, Text};

use super::SettingsView;
use super::rows::Announced as _;

/// How wide the dialog stands.
const WIDTH: gpui::Pixels = px(600.);
/// How thick a drive's usage meter draws.
const METER: gpui::Pixels = px(6.);
/// How large the drive glyph on a card draws.
const GLYPH: gpui::Pixels = px(18.);
/// The drive cards across the dialog before they wrap.
const COLUMNS: u16 = 3;
/// The bytes in a gigabyte, the unit free space is shown in.
const GIGABYTE: u64 = 1 << 30;

/// The dialog that chooses where played tracks are kept: the local drives as cards with their
/// free space, or any folder through the system picker, and Move.
pub(super) struct CachePlace {
    /// The local drives, `None` while they are still being read.
    drives: Option<Vec<Drive>>,
    /// The folder the tracks would move to. It starts as the folder they are in.
    target: PathBuf,
    /// The free and total bytes where `target` is when it came from the picker and no listed
    /// drive holds it.
    room: Option<(u64, u64)>,
    _list: Task<()>,
    _room: Option<Task<()>>,
}

impl SettingsView {
    /// Opens the dialog and starts reading the drives in the background.
    pub(super) fn open_cache_place(&mut self, cx: &mut Context<Self>) {
        let list = cx.spawn(async move |this, cx| {
            let drives = cx
                .background_executor()
                .spawn(async { drives::list() })
                .await;
            this.update(cx, |this, cx| {
                if let Some(place) = this.cache_place.as_mut() {
                    place.drives = Some(drives);
                    cx.notify();
                }
            })
            .ok();
        });
        self.cache_place = Some(CachePlace {
            drives: None,
            target: self.playback.read(cx).cache_folder(),
            room: None,
            _list: list,
            _room: None,
        });
        self.playback
            .update(cx, |playback, cx| playback.measure_storage(cx));
        cx.notify();
    }

    /// Closes the dialog without moving anything. Returns false when it was not up.
    pub(super) fn close_cache_place(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.cache_place.take().is_some();
        if was {
            cx.notify();
        }
        was
    }

    /// Opens the system folder picker and makes the folder picked the target.
    fn pick_cache_folder(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let paths = match receiver.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Err(error)) => {
                    log::warn!("settings: cannot open the file dialog: {error:#}");
                    cx.update(|cx| {
                        state::Toasts::show(state::Outcome::Failed, "toast-file-dialog-failed", cx)
                    });
                    return;
                }
                _ => return,
            };
            let Some(folder) = paths.into_iter().next() else {
                return;
            };
            this.update(cx, |this, cx| this.aim_cache(folder, cx)).ok();
        })
        .detach();
    }

    /// Makes `folder` the target and measures the room there when no listed drive holds it.
    fn aim_cache(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let Some(place) = self.cache_place.as_mut() else {
            return;
        };
        place.room = None;
        place._room = None;
        let listed = place
            .drives
            .as_deref()
            .and_then(|list| drives::holding(list, &folder))
            .is_some();
        if !listed {
            let asked = folder.clone();
            place._room = Some(cx.spawn(async move |this, cx| {
                let room = cx
                    .background_executor()
                    .spawn(async move { drives::space(&asked) })
                    .await;
                this.update(cx, |this, cx| {
                    if let Some(place) = this.cache_place.as_mut() {
                        place.room = room;
                        cx.notify();
                    }
                })
                .ok();
            }));
        }
        place.target = folder;
        cx.notify();
    }

    /// Starts the move to the target and closes the dialog.
    fn commit_cache_place(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.cache_place.take() else {
            return;
        };
        self.playback
            .update(cx, |playback, cx| playback.move_cache(place.target, cx));
        cx.notify();
    }

    /// The dialog: a card per drive, the folder picker, where the tracks go and how much
    /// moves, and Cancel and Move.
    pub(super) fn cache_place_modal(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let place = self.cache_place.as_ref()?;
        let theme = *cx.theme();
        let playback = self.playback.read(cx);
        let current = playback.cache_folder();
        let used = playback.usage().map(|(cache, _)| cache);
        let moving = playback.moving_cache();
        let default = Vault::default_cache();

        let cards = place.drives.as_ref().map(|list| {
            let count = list.len();
            let chosen = drives::holding(list, &place.target).map(|drive| drive.mount.clone());
            let home = drives::holding(list, &current).map(|drive| drive.mount.clone());
            super::rows::grid(COLUMNS, window, cx)
                .id("cache-drives")
                .role(Role::RadioGroup)
                .aria_label(t!("settings-cache-place-title"))
                .children(list.iter().enumerate().map(|(index, drive)| {
                    let holds_current = home.as_ref() == Some(&drive.mount);
                    let full = !holds_current && used.is_some_and(|used| drive.free < used);
                    let selected = chosen.as_ref() == Some(&drive.mount);
                    let name = match drive.label.is_empty() {
                        true => drive.name(),
                        false => format!("{} {}", drive.name(), drive.label),
                    };
                    let target = match holds_current {
                        true => current.clone(),
                        false => aim(drive, list, &default),
                    };
                    OptionCard::new(SharedString::from(format!("cache-drive-{}", drive.name())))
                        .choice(name.clone().into(), selected, index, count)
                        .thumb_height(theme.metrics.list_row)
                        .thumb(card(drive, &name, cx))
                        .label(free(drive))
                        .selected(selected)
                        .disabled(full)
                        .when(full, |card| card.tooltip("settings-cache-drive-full"))
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.aim_cache(target.clone(), cx)),
                        )
                        .into_any_element()
                }))
                .into_any_element()
        });
        let cards = cards.unwrap_or_else(|| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_color(theme.muted_foreground)
                .child(ui::Spinner::new("cache-drives-loading"))
                .child(t!("settings-cache-place-listing"))
                .into_any_element()
        });

        let room = place
            .drives
            .as_deref()
            .and_then(|list| drives::holding(list, &place.target))
            .map(|drive| drive.free)
            .or_else(|| place.room.map(|(free, _)| free));
        let same = place.target == current;
        let fits = match (used, room) {
            (Some(used), Some(room)) => room >= used,
            _ => false,
        };
        let shown = place.target.display().to_string();
        let summary = match (same, used) {
            (true, _) => t!("settings-cache-place-same"),
            (false, Some(used)) => t!(
                "settings-cache-place-saved",
                path = shown.as_str(),
                size = super::storage::size(Some(used)).to_string()
            ),
            (false, None) => t!(
                "settings-cache-place-saved-measuring",
                path = shown.as_str()
            ),
        };

        Some(
            Modal::new("cache-place", t!("settings-cache-place-title"))
                .w(WIDTH)
                .close_button()
                .child(cards)
                .child(
                    ui::spoken("cache-place-summary", summary)
                        .mt_3()
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div().mt_3().flex().child(
                        Button::new("cache-place-other")
                            .small()
                            .tonal()
                            .icon("icons/folder-open.svg")
                            .label(t!("settings-cache-place-other"))
                            .on_click(cx.listener(|this, _, _, cx| this.pick_cache_folder(cx))),
                    ),
                )
                .action(
                    Button::new("cache-place-cancel")
                        .ghost()
                        .label(t!("common-cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_cache_place(cx);
                        })),
                )
                .action(
                    Button::new("cache-place-move")
                        .primary()
                        .label(t!("settings-cache-place-move"))
                        .disabled(same || !fits || moving)
                        .on_click(cx.listener(|this, _, _, cx| this.commit_cache_place(cx))),
                )
                .on_dismiss(cx.listener(|this, _, _, cx| {
                    this.close_cache_place(cx);
                }))
                .into_any_element(),
        )
    }
}

/// Where tracks go on `drive`: Maple's own cache folder when the drive holds it, and a Maple
/// folder at the drive's root otherwise.
fn aim(drive: &Drive, list: &[Drive], default: &Path) -> PathBuf {
    match drives::holding(list, default).map(|home| &home.mount) == Some(&drive.mount) {
        true => default.to_owned(),
        false => Vault::cache_on(&drive.mount),
    }
}

/// The inside of a drive card: the drive glyph, its name and a meter of how full it is.
fn card(drive: &Drive, name: &str, cx: &gpui::App) -> impl IntoElement {
    let theme = *cx.theme();
    let full = match drive.total {
        0 => 0.,
        total => 1. - drive.free as f32 / total as f32,
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .justify_center()
        .gap_2()
        .px_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(
                    svg()
                        .path(icons::path("icons/hard-drive.svg"))
                        .flex_none()
                        .size(GLYPH)
                        .text_color(theme.foreground),
                )
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.to_owned()),
                ),
        )
        .child(
            div()
                .w_full()
                .h(METER)
                .rounded_full()
                .overflow_hidden()
                .bg(theme.border)
                .child(
                    div()
                        .h_full()
                        .w(relative(full.clamp(0., 1.)))
                        .bg(theme.foreground),
                ),
        )
}

/// "88 GB free of 476 GB" for `drive`, in whole gigabytes.
fn free(drive: &Drive) -> SharedString {
    t!(
        "settings-cache-drive-free",
        free = (drive.free / GIGABYTE) as i64,
        total = (drive.total / GIGABYTE) as i64
    )
}
