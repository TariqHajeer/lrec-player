# Status

Last updated: 2026-12-27

## Works

- 29 different recordings from several courses open completely, with screen, sound and chat.
- Browser player: jumping, slide marks, clickable chat, speeds, remembers the position, several files at once, English
  and Arabic, phone layout, saves MP4 or WAV.
- Opening with a double click or Enter, once the player is installed from a website. Several files at once too.
- `lrec convert`: MP4 with AAC sound and the chat as subtitles.

## How far it was tested

| | |
| --- | --- |
| Brave 158 and Firefox 151 on Linux | playing, jumping, saving MP4 |
| Double click, Enter, three files at once | Brave 158 in GNOME Files on Fedora 42, installed from `localhost` |
| Android | only a simulated screen in a computer browser |
| Sound decoder | identical to FFmpeg's on three lectures |
| Browser and command line tool | identical sound and picture on all recordings |
| VLC 3.0.23 on Linux | opens MP4 files made in Brave and Firefox |

Never tested: Windows, macOS, Safari, real phones, the double click on Linux desktops other than GNOME, `lrec` outside
Linux, and MP4 with VP9 or AAC made in a browser (every browser tried so far chose H.264 and Opus).

## Known limits

- An MP4 saved in a browser on Linux has Opus sound, which some older iPhones and TVs may not play. `lrec convert`
  always makes AAC.
- The double click needs Chrome, Edge or Brave on a computer. Firefox, Safari and phones cannot do it.
- If "Don't open" was remembered on the first double click, the player opens without the lecture until the setting is turned
  on again (README). The browser highlights "Don't open", and the page cannot change that; it shows a hint.
- Browsers without WebCodecs cannot save MP4; the menu says so, and WAV still works.
- An MP4 loses the last pixel column or row if the lecture has an odd size.
- Speaker names are known only for people who also wrote in the chat.

## Next

1. A lecture that plays in the old player but that the old software cannot convert to video. We do not have the file
   yet. Follow "A lecture does not open" in [DEVELOPMENT.md](DEVELOPMENT.md).
2. Try a real Android phone, Windows and macOS.
3. Turn on GitHub Pages (Settings, Pages, `main`, root), after the lectures have been checked. The files for it are
   ready. Until then the link in the README does not work. Then try the double click on Windows and macOS.
4. Perhaps a VLC plugin, see below.

## Idea: VLC plugin

Looked at, not started. VLC's Lua extensions cannot add a file format, so it must be a native demuxer that uses `core`.

- Possible on Linux and Windows, probably on macOS. Not on Android or iPhone, where VLC takes no plugins.
- Needs the VLC 3.0 headers (`vlc-devel` on Fedora), one build for each system, and another for VLC 4.
- Students would have to copy the file into VLC's plugin folder as administrator.
- It could show the screen, play the sound, jump quickly and show the chat as subtitles. The clickable chat, slide
  marks and Arabic interface would be missing.

So it would be an extra for people who prefer VLC, not a replacement for the page.
