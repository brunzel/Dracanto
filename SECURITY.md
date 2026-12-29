# Security

## Report a vulnerability

Please report it privately, not in a public issue:
[open a private report](https://github.com/brunzel/Dracanto/security/advisories/new). You need a
GitHub account. English and German are both fine.

Helpful are:

- the version of Dracanto and your system,
- what somebody could do with the vulnerability, and what they need for it, for example access to
  the same Wi-Fi or a song file that you open,
- the steps or a file that shows it. Please use an invented song, no protected one.

## Versions

Only the [newest release](https://github.com/brunzel/Dracanto/releases/latest) gets corrections.
Please check first whether the vulnerability is still there.

## Where Dracanto meets data of others

- **The page for the phones.** With phones as microphones and in Open Mic, the game opens an HTTPS
  page in your own network, on port 8443 or one of the ten after it. If phones are registered, it
  does so at every start. The link in the QR code contains a random key. Without it, the page gives
  out no songs and lets no phone in. [How it works](docs/PHONES.md#how-it-works)
- **Files.** Songs with their text, sound, pictures and video, MIDI files, themes and the
  `Ultrastar.db` of another program can come from strangers. Symphonia decodes sound, FFmpeg video.
- **One download.** Only when you confirm it, the game loads the model for the
  [vocal separation](docs/help/en/settings.md#vocal-separation). It uses HTTPS only and installs the
  file only if its SHA-256 checksum is right.

A vulnerability in FFmpeg itself belongs to the [FFmpeg project](https://ffmpeg.org/security.html).
Please report it here too if the packages of Dracanto need a newer version.

## Known and intended

- The browser of the phone warns once, because the computer signs its page itself.
- Whoever has the QR code and is in the same network can join, see the list of songs, listen to
  them and read their lyrics. To make old codes invalid, close the game and delete the folder
  `phones` in the [data folder](docs/help/en/data.md#where-it-is).
- The programs are not signed by a registered developer. GitHub shows the SHA-256 checksum of each
  file on the page of the release.

---

*This text was written with AI. See [Made with AI](README.md#made-with-ai).*
