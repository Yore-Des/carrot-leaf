<pre>
 ██████╗ █████╗ ██████╗ ██████╗  ██████╗ ████████╗
██╔════╝██╔══██╗██╔══██╗██╔══██╗██╔═══██╗╚══██╔══╝
██║     ███████║██████╔╝██████╔╝██║   ██║   ██║
██║     ██╔══██║██╔══██╗██╔══██╗██║   ██║   ██║
╚██████╗██║  ██║██║  ██║██║  ██║╚██████╔╝   ██║
 ╚═════╝╚═╝  ╚═╝╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝    ╚═╝
</pre>

**Download videos and convert files in your terminal.** Carrot works with YouTube and
1,300+ other sites. It also converts video, audio and images on your computer to 51 formats.

[![PyPI version](https://img.shields.io/pypi/v/carrot-leaf?label=PyPI&color=ff8a00&style=flat-square)](https://pypi.org/project/carrot-leaf/)
[![Build status](https://img.shields.io/github/actions/workflow/status/Yore-Des/carrot-leaf/ci.yml?branch=main&label=build&style=flat-square)](https://github.com/Yore-Des/carrot-leaf/actions/workflows/ci.yml)
[![macOS, Linux and Windows](https://img.shields.io/badge/macOS%20%C2%B7%20Linux%20%C2%B7%20Windows-333333?style=flat-square)](#install)
[![MIT license](https://img.shields.io/badge/license-MIT-89ba65?style=flat-square)](https://github.com/Yore-Des/carrot-leaf/blob/main/LICENSE)

[Install](#install) · [Quick start](#quick-start) · [Tour](#tour) · [Command line](#command-line) · [User guide](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md) · [License](#license)

![Carrot previewing a six-video playlist while another video downloads at 5.1 MB/s](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/queue.png)

Paste the next link while a download runs. Carrot remembers unfinished jobs when you quit.

## Install

**macOS and Linux**

```sh
curl -LsSf https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/install.ps1 | iex"
```

The script installs [uv](https://docs.astral.sh/uv/), the app,
its own yt-dlp and Deno, and ffmpeg (about 50 MB). You don't need anything set up first.

<details>
<summary>Already use uv or pipx?</summary>

```sh
uv tool install carrot-leaf
# Or use pipx with Python 3.10+
# pipx install carrot-leaf

carrot setup  # optional, downloads ffmpeg before first launch
```

To skip the ffmpeg download in the install script, set `CARROT_LEAF_NO_FFMPEG=1`.
Carrot then fetches it in the background the first time you open it.

</details>

## Quick start

1. Run `carrot` in your terminal.
2. Paste a video link, or type a YouTube search and press <kbd>Enter</kbd>.
3. Press <kbd>Tab</kbd> to leave the URL bar, then <kbd>d</kbd> to save an MP4 in Downloads.

Use <kbd>c</kbd> to choose the format and quality, trim a clip or add subtitles.
Press <kbd>Esc</kbd> to return to the URL bar. You can also click the shortcuts at the bottom.

## Tour

### Pick three videos from a playlist

Press <kbd>e</kbd> to open the list, <kbd>n</kbd> to clear it and <kbd>Space</kbd> to select
each video you want. The total at the bottom updates as you go. Choose **Done**, then
press <kbd>d</kbd> to download your selection.

![The playlist picker with three of six videos selected for a total of 19 minutes](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/playlist.png)

### Convert several photos at once

Press <kbd>Ctrl</kbd> + <kbd>T</kbd>, drop your files into the terminal and press <kbd>c</kbd>.
Here, Carrot will save three photos as full-size JPEGs and remove their metadata.
The copies go next to the originals.

![The Convert dialog showing JPG, original size and metadata removal for three files](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/convert.png)

### Find a moment you remember

Press <kbd>/</kbd> to search saved captions. Type a phrase in quotes, then press
<kbd>Enter</kbd> to play from the match or <kbd>c</kbd> to save a 30-second clip around it.

| Shortcut | What it opens |
| --- | --- |
| <kbd>h</kbd> | Download and conversion history |
| <kbd>w</kbd> | New videos from channels and playlists you follow |
| <kbd>t</kbd> | Theme picker, including Carrot light |
| <kbd>s</kbd> | Settings for folders, file names, speed and more |

[All keyboard shortcuts](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#keys) · [Supported formats](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#formats) · [Troubleshooting](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#troubleshooting)

## Command line

Use Carrot in scripts or run a single job from your shell. Replace `URL` with a video link.

```sh
# Save a 30-second clip as a GIF
carrot get URL --start 1:30 --end 2:00 --format gif --quality 360

# Make smaller copies of your photos without location data
carrot convert *.heic --format jpg --max-kb 500 --strip-metadata

# Check for new videos without downloading them
carrot sync --check
```

[Command reference](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#command-line) · [Settings and files](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#settings-and-files)

## Project

Built by [Yore Des](https://github.com/Yore-Des) in Rust with [Ratatui](https://ratatui.rs),
[yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org).

[Build from source](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#development) · [Report an issue](https://github.com/Yore-Des/carrot-leaf/issues) · [Releases](https://github.com/Yore-Des/carrot-leaf/releases)

## License

[**MIT License**](https://github.com/Yore-Des/carrot-leaf/blob/main/LICENSE) · © 2026 Yore Des

Only download media you have the right to save, and follow each site's terms.
