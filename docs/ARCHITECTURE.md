# How it works

```
                    core  (Rust)
        reads .lrec, decodes screen, sound, chat
              /                        \
        wasm (Rust)                 cli (Rust)
   small bridge for browsers     the `lrec` command
             |                          |
    web/player.html  +  web/mp4.js    ffmpeg
   buttons, chat, seek bar, MP4    writes the MP4
             |                          |
     lrec-player.html                lecture.mp4
```

The page calls Rust. Rust never calls the page.

| Part | What it does |
| --- | --- |
| `core/src/lib.rs` | Splits the file into records, unscrambles the chat, finds slide changes, makes subtitle texts |
| `core/src/screen.rs` | The picture at any moment |
| `core/src/audio.rs` | Decodes every speaker and mixes them on one timeline |
| `core/src/truespeech.rs` | TrueSpeech decoder, a port of FFmpeg's (this is why the project is LGPL) |
| `cli/src/main.rs` | `lrec info`, `convert`, `wav`, `frame`, `bench` |
| `wasm/src/lib.rs` | Exports for the page: plain functions and pointers, no wasm-bindgen |
| `web/player.html` | The whole interface, plain JavaScript |
| `web/mp4.js` | Small MP4 writer, and 8 to 48 kHz conversion |
| `build.sh` | Compiles, then puts the WebAssembly (as base64) and `mp4.js` into `lrec-player.html` |
| `web/manifest.webmanifest`, `web/icon*` | Only for the website: makes the player installable and names it as the app for `.lrec` |
| `sw.js` | Only for the website: keeps a copy, so that the installed player starts without internet |
| `index.html`, `.nojekyll` | Only for the website: the short address, and GitHub serving the files as they are |

## Opening a lecture in the browser

1. The page reads the file and copies the bytes into WebAssembly memory (`alloc`, `load_lecture`).
2. Rust returns JSON: size, length, chat, slide times, speaker names, who speaks when, subtitles.
3. `audio_step` decodes the sound in small steps, so the page stays usable. The result becomes a WAV `Blob` for a
   normal `<audio>` element. That gives speed control without changed voices, and playing in the background.
4. The sound is the clock. For every screen refresh the page calls `seek(ms)`, and draws only the changed rectangle.

## Opening with a double click

A page opened from a file cannot receive files from the system, an installed web app can. So the same `lrec-player.html`
is also a website. Only there does it load the manifest and `sw.js`, and show an Install button if the browser offers it.

The browser registers the app for `.lrec`. On a double click it opens the player and hands over the files through
`launchQueue`; from there they go the same way as chosen files (`addFiles`). Each double click opens a new window, and
several selected files open in one.

`web/icon-192.png` and `web/icon-512.png` are made from `web/icon.svg` by hand; `build.sh` does not make them.

## Jumping

The file has one full picture and then only changes, so a moment can only be shown by replaying all changes before it.
The old player starts from the beginning each time. `Screen` keeps up to about 25 copies of the picture while it goes
through the lecture, and replays from the nearest one. A jump takes a few ms, and under about 0.1 s at worst.

## Sound timing

Packets hold 240 ms and are stamped with their arrival time, which is uneven. A packet is joined to the one before it,
unless it is more than 300 ms later than expected: then there was a pause. Every connection has its own decoder.

## Saving as MP4 in the browser

`makeVideo` in `player.html` uses the browser's encoders (WebCodecs) and `mp4.js`.

- It has its own `Screen` (`film_seek`), so the lecture can be watched meanwhile.
- A picture is encoded for each change, at most 10 a second and at least 1 a second, with a key picture every 15 s.
- Codecs are tried in this order: H.264, then VP9; AAC, then Opus. Browsers on Linux have no AAC encoder.
- The chat becomes a subtitle track, with the same texts that `lrec convert` uses (`Lecture::cues`).

## Decisions

| Decision | Reason |
| --- | --- |
| Browser page as the main player | One file for every system and for phones, nothing to install |
| Rust core, compiled twice | One reader for the page and the command line |
| Installable website for the double click | One solution for Windows, macOS and Linux, without a program for each. The downloaded page stays complete without it |
| No VLC plugin so far | Not possible on phones, and needs a build for each system. See STATUS.md |
| Own MP4 writer | ffmpeg for the browser is about 30 MB; this is under 200 lines |
| LGPL-2.1-or-later | Required by the TrueSpeech port |
| IP addresses are never shown | They are in the sound and chat records, and are private |
