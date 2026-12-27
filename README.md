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

[Install](#install) · [Quick start](#quick-start) · [Tour](#tour) · [Themes](#themes) · [Local files](#local-files) · [Privacy](#privacy) · [Command line](#command-line) · [User guide](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md) · [License](#license)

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

[YouTube search](#search-youtube) · [Video trimmer](#trim-a-video) · [Audio extraction](#extract-audio) · [Presets](#save-a-preset) · [Caption search](#find-a-line-in-a-video) · [Playlists](#pick-three-videos-from-a-playlist)

### Search YouTube

Type a few words in the URL bar and press <kbd>Enter</kbd>. Compare titles, channels
and runtimes, then use <kbd>↑</kbd> <kbd>↓</kbd> and <kbd>Enter</kbd> to load a video.
You can choose what to save before the download starts.

![Sample YouTube results for “pacific coast hikes” with Crossing the headland selected](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/youtube.png)

### Trim a video

Open one local video or a YouTube link with preview frames. Press <kbd>c</kbd> and
choose **Pick on the timeline**. Here the selection runs from 1:16 to 2:01, giving
you a 45-second clip.

![Carrot’s video trimmer showing a sunset preview and a 45-second selection on the timeline](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/trim.png)

| Move | Jump 10 seconds | Mark start | Mark end | Use clip |
| --- | --- | --- | --- | --- |
| <kbd>←</kbd> <kbd>→</kbd> | <kbd>Shift</kbd> + <kbd>←</kbd> or <kbd>→</kbd> | <kbd>[</kbd> | <kbd>]</kbd> | <kbd>Enter</kbd> |

Already know the timestamps? Type them directly into **Start** and **End**.

### Extract audio

Press <kbd>c</kbd> and choose **Audio** to save just the sound from a video.
Pick a format and bitrate, then choose **Convert**. Leave the clip fields blank
for the whole recording or set a range to keep just one part.

![Audio extraction from Headland.mkv with MP3 and 192 kbps selected](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/audio.png)

### Save a preset

In **Convert**, choose **+ save these settings as a preset** and give it a name.
This example saves a 192 kbps MP3 preset called **Podcast**. With **Default for
YouTube links** checked, pressing <kbd>d</kbd> on a YouTube video saves audio.

![Saving Podcast as the default MP3 preset for YouTube links](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/presets.png)

To use a preset without changing your defaults, press <kbd>1</kbd> through
<kbd>9</kbd> in **Convert** to apply the matching numbered preset.

### Find a line in a video

Remember someone saying “low tide” but forget which video it was? Press <kbd>/</kbd>
and type the words. Carrot searches saved captions on your computer and shows the
lines around each match.

![Dracula theme showing three matches for low tide and the surrounding captions at 1:42](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/search.png)

Press <kbd>Enter</kbd> to focus the results. Pick a match, then press <kbd>Enter</kbd>
to play from that moment in a supported player, or <kbd>c</kbd> to save a 30-second clip.

### Pick three videos from a playlist

Press <kbd>e</kbd> to open the list, <kbd>n</kbd> to clear it and <kbd>Space</kbd> to select
each video you want. The total at the bottom updates as you go. Choose **Done**, then
press <kbd>d</kbd> to download your selection.

![The playlist picker with three of six videos selected for a total of 19 minutes](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/playlist.png)

## Themes

Press <kbd>t</kbd> and use <kbd>↑</kbd> <kbd>↓</kbd> to try all eight themes live.
Press <kbd>Enter</kbd> to keep one or <kbd>Esc</kbd> to return to your previous theme.

![Carrot light preview with the orange ASCII logo, progress bar and all eight theme names](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/themes.png)

The tour shows **Dracula** in caption search, **Nord** in the file list,
**Gruvbox** in video conversion and **Tokyo Night** in Settings.

## Local files

Carrot converts video, audio and images on your computer without uploading them.
Press <kbd>Ctrl</kbd> + <kbd>T</kbd>, drop files into the terminal or press <kbd>f</kbd>
to browse, then press <kbd>c</kbd>. Carrot saves each copy beside its original.

![Nord theme showing three HEIC photos ready for batch conversion in the Convert files tab](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/files.png)

| Remove photo metadata | Change video format without quality loss |
| --- | --- |
| Choose **JPG** and set **Metadata** to **Remove** to strip EXIF data such as GPS coordinates from the copies. Use **Max size** to set a target in KB. | Choose **MP4** and **Same as original**. If the audio and video are compatible, Carrot shows **Fast copy** and copies the streams without re-encoding. |
| ![Three photos set to convert to JPEG at original size with metadata removed](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/convert.png) | ![Gruvbox theme showing a fast copy from MKV to MP4 with no quality loss](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/video.png) |

## Privacy

Press <kbd>s</kbd> to choose what Carrot reads and saves. This example shows clipboard
suggestions and caption saving switched off. Both are on by default.

![Tokyo Night settings with clipboard suggestions and caption saving unchecked and browser cookies off](https://raw.githubusercontent.com/Yore-Des/carrot-leaf/main/docs/screenshots/privacy.png)

- **Clipboard** — Turn off link suggestions to stop Carrot checking for copied links when you switch back.
- **Captions** — Turn off caption saving for future downloads. Existing captions stay in the local [transcripts folder](https://github.com/Yore-Des/carrot-leaf/blob/main/docs/guide.md#settings-and-files).
- **Browser cookies** — Off by default. Choose a browser only if you want Carrot to use its signed-in session for restricted videos.

Local conversions and saved-caption searches run on your machine. Carrot uses the
network for online searches, downloads, update checks and fetching FFmpeg if needed.

## Shortcuts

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
