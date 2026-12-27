# LREC Player

Opens `.lrec` lecture recordings (Linktivity / Inter-Tel web conferences) without the old Windows software:
screen, sound and chat.

## Browser player: `lrec-player.html`

One file that works offline, with nothing to install: no Rust and no server. Download it or clone this repository,
open `lrec-player.html` in a browser, then choose a lecture. You need your own `.lrec` file; there is no sample here.
Lectures are read on the device and never uploaded. Tested in Brave and Firefox on Linux;
reports from other browsers and phones are welcome.

| Key | Action |
| --- | --- |
| Space | play / pause |
| ← → | 10 seconds back / forward |
| J L | 1 minute back / forward |
| Page Up / Page Down | previous / next slide |
| F | full screen |

The download button saves the lecture as an MP4 video with the chat as subtitles, or only the sound as WAV. The video is
made by the browser itself, so this needs a recent browser. The menu says so if yours cannot do it.

It remembers where you stopped in each lecture. Clicking a chat message jumps to that moment.

### Open lectures with a double click

This needs Chrome, Edge or Brave on a computer. In other browsers and on phones, choose the lecture inside the page.

1. Open <https://tariqhajeer.github.io/lrec-player/> and click **Install**.
2. Double-click an `.lrec` file, or select it and press Enter. If another program opens, choose LREC Player under
   "Open with".
3. The browser asks once whether the player may open the file: tick **Remember my choice** and click **Open**.
   Careful, **Don't open** is the highlighted button.

The installed player also works without internet, and lectures still never leave the device.
Tested in Brave on Fedora (GNOME); not yet on Windows or macOS.

#### The player opens, but without the lecture

The browser has remembered "Don't open". Change it in the browser's settings for the player:

1. In the player's window open the menu (☰ or ⋮), choose **App info**, then **Settings**.
2. Turn on **Include this app as an option when opening files**, near the end of the page.
3. Double-click the lecture again.

If that does not help, choose **Uninstall** on the same page and install the player again.

## Command line: `lrec`

    lrec info FILE...
    lrec convert [-o DIR] FILE...   # MP4 with the chat as subtitles; needs ffmpeg

The chat includes the names of students. Think about that before you publish a video of a lecture.

## Build

Only needed for the command line or to change the code. Needs Rust and Python 3. `web/player.html` is the template
for the build and cannot open lectures itself.

    rustup target add wasm32-unknown-unknown
    ./build.sh
    cargo test

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the parts and how they work together
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, checking, and what to do with a lecture that does not open
- [docs/STATUS.md](docs/STATUS.md): what works, what was not tested, what is next
- [FORMAT.md](FORMAT.md): the `.lrec` file format

## Helping

Anyone may use, change and share this. Problems and pull requests are welcome.
If a lecture does not open, open an issue with the output of `lrec info FILE`. Please do not attach the lecture:
recordings contain names, chat messages and IP addresses of students.

After changing `core`, `wasm` or `web`, run `./build.sh` and commit the new `lrec-player.html`.

License: LGPL-2.1-or-later. The TrueSpeech decoder is a port of FFmpeg's.
