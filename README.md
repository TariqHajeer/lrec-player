# LREC Player

Opens `.lrec` lecture recordings (Linktivity / Inter-Tel web conferences) without the old Windows software:
screen, sound and chat.

## Browser player: `lrec-player.html`

One file that works offline. Download it, open it in a browser, then choose a lecture.
Lectures are read on the device and never uploaded. Tested in Chromium; reports from other browsers and phones are welcome.

| Key | Action |
| --- | --- |
| Space | play / pause |
| ← → | 10 seconds back / forward |
| J L | 1 minute back / forward |
| Page Up / Page Down | previous / next slide |
| F | full screen |

The download button saves the lecture as an MP4 video with the chat as subtitles, or only the sound as WAV. The video is
made by the browser itself, so this needs a recent Chrome, Edge, Brave, Firefox or Safari on a computer, or Chrome on Android.

It remembers where you stopped in each lecture. Clicking a chat message jumps to that moment.

## Command line: `lrec`

    lrec info FILE...
    lrec convert [-o DIR] FILE...   # MP4 with the chat as subtitles; needs ffmpeg

The chat includes the names of students. Think about that before you publish a video of a lecture.

## Build

    rustup target add wasm32-unknown-unknown
    ./build.sh
    cargo test

`core` reads the format, `cli` is the command, `wasm` + `web` make the browser player.
The format is described in [FORMAT.md](FORMAT.md).

## Helping

Anyone may use, change and share this. Problems and pull requests are welcome.
If a lecture does not open, open an issue with the output of `lrec info FILE`. Please do not attach the lecture:
recordings contain names, chat messages and IP addresses of students.

After changing `core`, `wasm` or `web`, run `./build.sh` and commit the new `lrec-player.html`.

License: LGPL-2.1-or-later. The TrueSpeech decoder is a port of FFmpeg's.
