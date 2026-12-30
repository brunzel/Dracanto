# Third-party notices

Dracanto is published under the [MIT License](LICENSE). It contains or uses the
following work of others.

## In the source code and in every package

| Work | Used for | License |
|---|---|---|
| [Fraunces](https://github.com/undercasetype/Fraunces), © 2018 The Fraunces Project Authors | headings, as a subset | SIL Open Font License 1.1, [text](crates/rsing-render/assets/fonts/OFL-Fraunces.txt) |
| [Source Sans 3](https://github.com/adobe-fonts/source-sans), © 2023 Adobe, with Reserved Font Name "Source" | texts, as a subset with the name Dracanto Sans | SIL Open Font License 1.1, [text](crates/rsing-render/assets/fonts/OFL-SourceSans3.txt) |
| [Noto Sans](https://github.com/notofonts) and its Bengali, Devanagari, Tamil and Telugu fonts, © The Noto Project Authors | other scripts | SIL Open Font License 1.1, texts in [assets/fonts/noto](crates/rsing-render/assets/fonts/noto) |
| [Noto Sans CJK](https://github.com/notofonts/noto-cjk), © 2014-2021 Adobe | Chinese, Japanese, Korean | SIL Open Font License 1.1, [text](crates/rsing-render/assets/fonts/noto/CJK-LICENSE.txt) |
| [UltraStar format specification](https://github.com/UltraStar-Deluxe/format), © 2023 UltraStar Karaoke | sections 1 to 7 of [docs/SONG-FORMAT.md](docs/SONG-FORMAT.md) | MIT, [text](packaging/licenses/UltraStar-format-MIT.txt) |
| Applause of the UltraStar Deluxe Challenge, Medley & Duet Mod r9.22 ([applause.mp3](crates/rsing-audio/assets/applause.mp3), unchanged) | applause after the songs of a medley | not known: brunzel(chen) added the file to the mod in 2009, and [USDX](https://github.com/UltraStar-Deluxe/USDX) lists its origin and license as unknown. The MIT License of Dracanto does not cover it |
| [Salamander Grand Piano](https://archive.org/details/SalamanderGrandPianoV3) V3 by Alexander Holm: 21 of its recordings as [piano.flac](crates/rsing-audio/assets/piano.flac), cut to five seconds, one channel, tuned, and brought to one loudness | piano notes in the song editor | CC BY 3.0, [text](packaging/licenses/Salamander-Grand-Piano-CC-BY-3.0.txt) |
| [Distance functions](https://iquilezles.org/articles/distfunctions/) by Inigo Quilez | rounded boxes and ellipses in the shaders | short published formulas, credited here |

[demucs-wgpu](https://github.com/eclipse005/demucs-wgpu/tree/96fd50f4138ae17c125b76d7731916cbafd62928)
declares MIT in its manifest and its README, but comes without the text of the license; the packages hold
[the usual one](packaging/licenses/crates/demucs-core.txt). Dracanto uses its Rust inference engine with ndarray and a
separate wgpu version. The optional [HTDemucs weights](https://huggingface.co/adefossez/HTDemucs)
are downloaded by the player and excluded from packages. Their page names no license; the MIT License of
Dracanto does not cover them. The installer uses ureq for HTTPS,
sha2 for integrity, tempfile for atomic installation and arboard to paste a mirror URL.
The cache uses bytemuck to store floating-point samples.

## In the packages only

| Work | Used for | License |
|---|---|---|
| [FFmpeg](https://ffmpeg.org) 7.1.3 | video decoding | LGPL 2.1 or later |
| [nv-codec-headers](https://github.com/FFmpeg/nv-codec-headers) 12.1, inside FFmpeg (Linux only) | video decoding on NVIDIA cards | MIT |
| [Vulkan-Headers](https://github.com/KhronosGroup/Vulkan-Headers) 1.3, inside FFmpeg (Linux only) | video decoding through Vulkan | MIT or Apache 2.0 |
| [Symphonia](https://github.com/pdeljanov/Symphonia) 0.5 and [option-ext](https://github.com/soc/option-ext) | audio decoding, folders of the system | MPL 2.0, [text](packaging/licenses/MPL-2.0.txt) |
| [gilrs](https://gitlab.com/gilrs-project/gilrs) | gamepads | MIT or Apache 2.0 |
| [Button lists of SDL](https://github.com/mdqinc/SDL_GameControllerDB), © 1997-2025 Sam Lantinga, inside gilrs | which button of a gamepad is which | Zlib, [text](packaging/licenses/SDL_GameControllerDB-Zlib.txt) |
| [SQLite](https://sqlite.org) | statistics | public domain |
| Parts of [nokhwa](https://github.com/l1npengtul/nokhwa) (macOS only) | pictures of a camera | Apache 2.0 |
| Rust crates | see `Rust-crates.txt` in the `licenses` folder of a package | mostly MIT, Apache 2.0, BSD, Zlib |
| Rust standard library | see `Rust-standard-library.html` in the same folder | MIT or Apache 2.0, and others for parts |
| Parts of [mingw-w64](https://www.mingw-w64.org) and [Zig](https://ziglang.org) (Windows only) | start of the program | [ZPL 2.1 and others](packaging/licenses/windows/mingw-w64.txt), [MIT](packaging/licenses/windows/Zig-MIT.txt) |
| libxkbcommon, libxkbcommon-x11, libxcb-xkb (Linux only) | keyboard | MIT and X11 licenses |
| [KDE Plasma protocol "blur"](https://invent.kde.org/libraries/plasma-wayland-protocols) (Linux only) | its interface definition, through winit | LGPL 2.1 or later |

FFmpeg is linked dynamically and built without its GPL and nonfree parts. Every
package holds its unchanged source code and the build configuration, and its
libraries may be replaced. Symphonia and option-ext are used unchanged; their
source code is available at the addresses above.

This software is based in part on the work of the Independent JPEG Group.

Some video and audio formats, for example H.264, HEVC and AAC, may be covered by
patents in some countries. The licenses above are copyright licenses and do not
include such patent rights.

## Rules and ideas

The points per beat, the line bonus and the pitch tolerances follow the scoring of
[Vocaluxe](https://github.com/Vocaluxe/Vocaluxe). The Challenge, the game modes
and the value of a chart follow a mod for
[UltraStar Deluxe](https://github.com/UltraStar-Deluxe/USDX). Dracanto implements
these rules with code of its own. See the [credits](docs/ARCHITECTURE.md#credits).

## Names

UltraStar, Vocaluxe, SingStar, macOS, Windows and other names belong to their
owners. They are used only to describe what Dracanto works with.

---

*This text was written with AI. See [Made with AI](README.md#made-with-ai).*
