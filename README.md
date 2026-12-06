<div align="center">

<img src="apps/desktop/.github/readme-icon.svg" alt="" width="96" height="96">

# Maple

**A native YouTube Music client for your desktop.**<br>
Your library, your playlists and the music on your disk, in one fast app.

[![Release](https://img.shields.io/github/v/release/Venipa/maple?style=flat-square&label=release&color=e2483f)](https://github.com/Venipa/maple/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Venipa/maple/total?style=flat-square&color=e2483f)](https://github.com/Venipa/maple/releases)
[![License](https://img.shields.io/badge/license-GPL--3.0-e2483f?style=flat-square)](apps/desktop/COPYING)
![Platforms](https://img.shields.io/badge/Windows%20·%20macOS%20·%20Linux-555?style=flat-square)

[**Download**](https://github.com/Venipa/maple/releases/latest) &nbsp;·&nbsp;
[Website](https://v2.youtube-music.app) &nbsp;·&nbsp;
[Themes](https://v2.youtube-music.app/themes) &nbsp;·&nbsp;
[Changelog](apps/desktop/CHANGELOG.md)

<br>

<img src=".github/screenshots/player.png" alt="Maple's expanded player, with the cover, Up next and lyrics" width="100%">

</div>

<br>

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Native, not a web page</h3>
      Written in Rust and drawn on the GPU with GPUI, the UI framework behind Zed. No Electron, no browser tab.
    </td>
    <td width="50%" valign="top">
      <h3>Streams and local files</h3>
      YouTube Music and the folders on your computer share one library, one queue and one search.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>Lyrics that follow along</h3>
      Synced lyrics from several sources, scrolling with the song in the player or beside it.
    </td>
    <td valign="top">
      <h3>Made to be yours</h3>
      Themes from the gallery, colours taken from the cover, five icon sets and four player bar layouts.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <h3>Sounds right</h3>
      Gapless playback, loudness normalisation, an equalizer and your choice of output.
    </td>
    <td valign="top">
      <h3>Plays well with others</h3>
      Discord status, scrobbling, Sessions to listen together, and 18 languages.
    </td>
  </tr>
</table>

<br>

<div align="center">
  <img src=".github/screenshots/home.png" alt="Home, with mixes and recommendations" width="49%">
  <img src=".github/screenshots/library.png" alt="The library with playlists and local files" width="49%">
</div>

## Install

| Platform | Get it |
| --- | --- |
| **Windows** | [`Maple-Setup.exe`](https://github.com/Venipa/maple/releases/latest) or the portable `.exe` |
| **macOS** (Apple silicon) | [`.dmg`](https://github.com/Venipa/maple/releases/latest) |
| **Linux** | The Nix flake, see [installing with Nix](apps/desktop/README.md#nix) |

Maple updates itself when a new version is out.

## Build from source

```sh
cd apps/desktop
cargo run --release --locked --package maple
```

The [desktop README](apps/desktop/README.md) covers Nix, translations and credits, and
[CONTRIBUTING](apps/desktop/CONTRIBUTING.md) how to send a change.

## License

[GPL-3.0-or-later](apps/desktop/COPYING). Maple is an unofficial client and is not affiliated with Google or YouTube.
It plays what your account can play: it does not download protected streams or get around a subscription.
