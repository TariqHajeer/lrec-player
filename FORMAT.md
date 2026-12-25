# The `.lrec` format

Worked out from 30 recordings (header version `V1.0.1.0`). Integers are little-endian.
The file is a list of records until its end.

## Record

| Offset | Size | Meaning |
| --- | --- | --- |
| 0 | 4 | time in ms |
| 4 | 4 | zero |
| 8 | 2 | `10 04` |
| 10 | 3 | length: bytes after offset 13 |
| 13 | 1 | kind: 1 chat, 2 sound, 3 screen |
| 15 | 1 | flags; for the screen, bit 1 = compressed |
| 21 | | body |

The first record is a header. It holds NUL-ended texts: record count, length in ms, `Linktivity`, and the
number of screen, sound and chat records. These are not always right, so the reader ignores them.

## Screen

Three bytes, then a list of operations. When compressed, the three bytes are the unpacked size and the
operations are one zlib stream. There is one full picture at the start, then only changed areas.

| Operation | Data |
| --- | --- |
| `00` rectangle | x, y, width, height, byte count (4 bytes each), then one palette index per pixel, top row first |
| `02` palette | 256 × blue, green, red, 0 |
| `0b` size | width, height, …, 32 bytes in total |

## Sound

`00 00 00 01 00`, id length, `00`, connection id (contains an IP address), 17 bytes, then 8 frames of 32 bytes.
The codec is DSP Group TrueSpeech, 8 kHz mono, 240 samples per frame. Each connection is its own stream.
A 0-frame packet marks the end of speech.

## Chat

Starts at offset 19. XOR with the repeating key `tmgbxdjfqavnrhewczksypluio`. Then 7 bytes, and four NUL-ended
UTF-8 texts: date, name, connection id, message.
