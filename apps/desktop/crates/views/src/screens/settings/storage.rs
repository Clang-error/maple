use gpui::prelude::*;
use gpui::{AnyElement, App, Context, SharedString, div};
use i18n::t;
use state::{Maple, Network, Outcome, Toasts};
use ui::{ActiveTheme as _, Button};

use super::rows::{Row, outward};
use super::{Group, SettingsView, Slot};
use crate::shared::confirm::{Confirm, Kind};

/// The bytes in a gigabyte, the unit the cache limit is set in.
const GIGABYTE: u64 = 1 << 30;
const MEGABYTE: u64 = 1 << 20;
/// The most characters of the cache folder the Location row shows before it cuts the middle.
const PATH_CHARS: usize = 56;

impl SettingsView {
    /// The storage section: the cache of played tracks with what it takes and a way to empty
    /// it, offline mode, and what the downloads take. The cache settings show only for a
    /// provider whose played tracks are kept, and the way to the downloads folder only for one
    /// that saves them as plain files. The space each takes always shows, since files stay on
    /// disk across providers.
    pub(super) fn storage_groups(&self, cx: &App) -> Vec<Group> {
        let capabilities = self.session.read(cx).capabilities();
        let mut cache = Vec::new();
        if capabilities.keeps {
            cache.push(Slot::KeepTracks);
            if self.playback.read(cx).keep_tracks() {
                cache.push(Slot::CacheSize);
                cache.push(Slot::CacheLocation);
            }
        }
        cache.push(Slot::CacheUsage);
        let mut downloads = vec![Slot::OfflineMode];
        if capabilities.downloads && capabilities.plain_downloads {
            downloads.push(Slot::OpenDownloads);
        }
        downloads.push(Slot::DownloadsUsage);
        vec![
            Group::new("settings-group-cache").rows(cache),
            Group::new("settings-group-downloads").rows(downloads),
        ]
    }

    /// What the cached tracks take on disk, with a button that removes them all. Downloads stay.
    pub(super) fn cache_usage_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let used = self.playback.read(cx).usage().map(|(cache, _)| cache);
        let control = div()
            .flex()
            .items_center()
            .gap_3()
            .child(ui::spoken("cache-used", size(used)).text_color(theme.muted_foreground))
            .child(
                Button::new("clear-cache")
                    .label(t!("settings-cache-clear"))
                    .small()
                    .tonal()
                    .disabled(used.is_none_or(|used| used == 0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.playback
                            .update(cx, |playback, cx| playback.clear_cache(cx));
                    })),
            );
        self.row(t!("settings-space-used"), control.into_any_element())
    }

    /// Where played tracks are kept, the folder as the muted detail, with a button that opens
    /// the dialog to move them.
    pub(super) fn cache_location_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let playback = self.playback.read(cx);
        let folder = shortened(&playback.cache_folder().display().to_string());
        let control = Button::new("cache-location-change")
            .label(t!("settings-cache-change"))
            .icon("icons/folder-open.svg")
            .small()
            .tonal()
            .disabled(playback.moving_cache())
            .on_click(cx.listener(|this, _, _, cx| this.open_cache_place(cx)));
        Row::new(t!("settings-cache-location"), control.into_any_element())
            .detail(folder.into())
            .into_any_element()
    }

    /// Offline mode, which keeps Maple to what was downloaded until it is turned off again.
    pub(super) fn offline_mode_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = Network::offline(cx);
        super::rows::switch_row("offline-mode", t!("settings-offline-mode"), on, cx)
            .on_click(move |_, _, cx| {
                let network = Network::global(cx);
                network.update(cx, |network, cx| network.set_offline(!on, cx));
            })
            .into_any_element()
    }

    /// The row that opens the folder the active provider's downloads are saved in as plain
    /// audio files. The folder is made when nothing was downloaded yet.
    pub(super) fn open_downloads_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let provider = self.session.read(cx).provider_slug();
        let vault = self.playback.read(cx).vault().clone();

        outward("open-downloads", t!("settings-downloads-open"), None, cx)
            .disabled(provider.is_none())
            .on_click(move |_, _, cx| {
                let Some(provider) = provider else { return };
                let opened = vault
                    .downloads_of(provider)
                    .and_then(|folder| open::that_detached(folder).map_err(Into::into));
                if let Err(error) = opened {
                    log::warn!("settings: cannot open the {provider} downloads: {error:#}");
                    Toasts::about(
                        Outcome::Failed,
                        "toast-open-failed",
                        t!("settings-downloads-open"),
                        cx,
                    );
                }
            })
            .into_any_element()
    }

    /// What the downloads take on disk, with a button that removes them all once confirmed.
    pub(super) fn downloads_usage_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let used = self
            .playback
            .read(cx)
            .usage()
            .map(|(_, downloads)| downloads);
        let control = div()
            .flex()
            .items_center()
            .gap_3()
            .child(ui::spoken("downloads-used", size(used)).text_color(theme.muted_foreground))
            .child(
                Button::new("remove-downloads")
                    .label(t!("settings-downloads-remove"))
                    .small()
                    .tonal()
                    .disabled(used.is_none_or(|used| used == 0))
                    .on_click(|_, _, cx| {
                        Confirm::ask(
                            Kind::Downloads,
                            |cx| {
                                let downloads = Maple::global(cx).downloads.clone();
                                downloads.update(cx, |downloads, cx| downloads.remove_all(cx));
                            },
                            cx,
                        );
                    }),
            );
        self.row(t!("settings-space-used"), control.into_any_element())
    }
}

/// `path` cut in the middle to [`PATH_CHARS`] characters, so its drive and last folders show.
fn shortened(path: &str) -> String {
    let count = path.chars().count();
    if count <= PATH_CHARS {
        return path.to_owned();
    }
    let head = PATH_CHARS / 3;
    let tail = PATH_CHARS - head - 1;
    let start = path.chars().take(head).collect::<String>();
    let end = path.chars().skip(count - tail).collect::<String>();
    format!("{start}…{end}")
}

/// A size in bytes as a short label: gigabytes to one decimal from a gigabyte up, whole
/// megabytes below. Nothing measured yet reads as measuring.
pub(super) fn size(bytes: Option<u64>) -> SharedString {
    let Some(bytes) = bytes else {
        return t!("settings-size-measuring");
    };
    let mut args = i18n::FluentArgs::new();
    match bytes >= GIGABYTE {
        true => {
            args.set("value", format!("{:.1}", bytes as f64 / GIGABYTE as f64));
            i18n::lookup("unit-gb", Some(&args))
        }
        false => {
            args.set("value", (bytes / MEGABYTE) as i64);
            i18n::lookup("unit-mb", Some(&args))
        }
    }
}
