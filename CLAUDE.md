# LREC Player: notes for Claude and other contributors

Opens `.lrec` lecture recordings without the old Windows software. Rust core, used by a command line tool and by a
one-file browser player.

Read before changing something:

- [docs/STATUS.md](docs/STATUS.md): what works, what was never tested, what is next
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the parts, who calls whom, and why it is built this way
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): building, checking, traps, and what to do with a lecture that does not open
- [FORMAT.md](FORMAT.md): the file format

Rules:

- Never commit a lecture, or anything taken from one: they contain students' names, chat and IP addresses.
  Tests in the repository use a made-up recording.
- Do not edit `lrec-player.html`. Edit `web/` or the Rust code, run `./build.sh`, and commit the result with the change.
- In code that reaches the browser, `usize` has 32 bits. See the traps in DEVELOPMENT.md.
- A passing command line test says nothing about the browser. Run `tests/browser` as well.
- Work on a branch and open a pull request; `main` changes only through pull requests.
- Keep the page working offline from one file: no CDN, no framework, no server. The website files (`index.html`, `sw.js`,
  `web/manifest.webmanifest`) may only add installing and the double click; nothing else may depend on them.
- Every text in the page exists in English and Arabic (`TEXT` in `web/player.html`).
- Update STATUS.md when something gets done, tested or found broken.
