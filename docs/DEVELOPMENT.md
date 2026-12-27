# Working on it

## Build

    rustup target add wasm32-unknown-unknown    # once
    ./build.sh

This makes `target/release/lrec` and `lrec-player.html`. The build replaces your home folder in the compiled files, so
that your user name is not published.

## Check

    cargo test
    cargo clippy --all --all-targets

Then in a real browser, with your own lectures (they stay on your computer). Needs Node, ffmpeg and a build:

    cd tests/browser
    npm install && npx playwright install chromium
    node check.mjs ~/folder-with-lectures

It compares the browser's sound and picture with the command line tool for every lecture, tests jumping and a damaged
file, and saves the shortest lecture as MP4. To use an installed Chrome, Edge or Brave instead, which can have other
encoders:

    BROWSER=/usr/bin/brave-browser node check.mjs ~/folder-with-lectures

Firefox is not covered by this script and has to be tried by hand.

Look at these by hand after changing the page: a phone-size window, Arabic, and the opened speed list (test tools
cannot see it, because the system draws it).

The double click has to be tried by hand too. `localhost` counts as a safe website, so it works before publishing:

    python3 -m http.server 8000 --bind 127.0.0.1    # in the project folder, then open http://localhost:8000

Install the player from there, double-click a lecture, and uninstall it afterwards in the window's menu.

## A lecture does not open or looks wrong

1. `lrec info FILE`. "file is incomplete" means that a record could not be read and the rest was ignored.
2. Compare `lrec frame FILE SECONDS out.ppm` and `lrec wav FILE out.wav` with the page. If only the page is wrong, the
   problem is in `wasm` or `web`, or it is a 32-bit problem.
3. If both are wrong, look at the bytes at the first unreadable record and compare them with FORMAT.md. All known files
   have header version `V1.0.1.0`; another version may have other records.
4. If there is an official AVI of the same lecture, compare with it. Its sound is about 0.2 s later than ours, evenly.
5. Add the case to the made-up recording in `core/tests/recording.rs`, not the lecture itself.

## Traps

- **32-bit `usize` in the browser.** `ms as usize * 8000 / 1000` overflowed after 8:57, and the voice ran ahead of the
  slides, only in the browser. Release builds now stop on overflow. Times over 24 hours are treated as damage.
- **Firefox writes a malformed H.264 header** (`avcC`, seen in 151). `avcSetup` in `mp4.js` rebuilds it from the first
  picture. Players such as VLC forgive the bad one, phones may not.
- **WebAssembly memory moves when it grows.** Make a new typed array after every call into Rust.
- **Exported names can clash with system functions.** An export named `open` broke the normal build.
- **The opened list of a `<select>`** has the system's colours unless `color-scheme` and `option` colours are set.
- **Several rectangles in one screen record** are normal; read until the data ends.
- **A double-clicked file must reach the browser as a path.** Given a `file://` address, Brave 158 and Chromium 161 on
  Linux open the player but refuse the file (`SecurityError` from `getFile`). GNOME sends paths, although the app's entry
  asks for addresses (`%U`). Do not test with a hand-written `file://` command.
- **"Don't open" can be remembered.** The browser then starts the player without the file and removes the rule for
  `*.lrec` from the system, but leaves the app entry. The page only sees an empty launch, so it shows a hint (`nofile`).
- **The counts and length in the file header can be wrong.** One known file claims twice its real length.
