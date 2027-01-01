# Working rules

Rules for people and coding agents who change Dracanto, a karaoke game in Rust.
Crates, binary target and environment variables carry the short name `rsing`.

## Read first

| Document | When |
|---|---|
| [README.md](README.md) | always: what the game is |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | always: crates, invariants and the reasons for design decisions |
| [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) | building, testing, exporting scenes, packaging |
| [docs/GUIDE.md](docs/GUIDE.md) | changing anything that players see |
| [docs/help](docs/help/en/getting-started.md) | the same: these pages are the help in the game |
| [docs/SONG-FORMAT.md](docs/SONG-FORMAT.md) | parsing, timing or metadata of songs |
| [docs/LOCALIZATION.md](docs/LOCALIZATION.md) | adding or changing text on the screen |
| [docs/CANTI.md](docs/CANTI.md) | the 3D model and its animations |
| [docs/PHONES.md](docs/PHONES.md) | phones as microphones; [the plan](docs/OPEN-MIC-PLAN.md) of the party mode Open Mic |
| [docs/HYBRID-PITCH-DETECTION.md](docs/HYBRID-PITCH-DETECTION.md) | pitch detection, echo cancellation and the delay that is measured while singing |

If a document and the code disagree, the code and its tests are right. Fix the
document.

## Crates

| Crate | Owns |
|---|---|
| `rsing-format` | UltraStar model, parser, validation, lossless document for editing, beat and time conversion |
| `rsing-library` | song scanning, settings, profiles and statistics, saving charts |
| `rsing-audio` | decoding, output, resampling, fades and the song clock |
| `rsing-video` | FFmpeg decoding, hardware acceleration, frame scheduling, video rendering |
| `rsing-pitch` | pitch detection, echo cancellation and delay estimation |
| `rsing-stems` | optional separation of the vocals: model, worker and cache |
| `rsing-scoring` | note matching and scores |
| `rsing-render` | wgpu primitives, text, icons, images, themes and the 3D renderer |
| `rsing-ui` | state, layout and draw lists of all screens |
| `rsing-platform` | operating system: paths, displays, hardware selection, microphones |
| `rsing-bin` | the executable: wiring and ownership of live media |
| `rsing-phone`, `rsing-phone-web` | phones as microphones: server, guests, wishes and queue; the page on the phone |

Put behavior into the narrowest crate that owns it. Keep state and math testable
without a window; keep GPU, device and media access at the edges.

## Invariants

- The sample counter of the audio output is the only song clock. Video, lyrics,
  pitch samples and scoring read it. The UI never advances song time.
- `#BPM` counts quarter beats as UltraStar does. Pitch `0` is C4 (MIDI 60). Honor
  `#MP3` and `#RELATIVE`. Warn about unsupported tags and skip them; do not guess.
- A score is 0–10,000 per player. Golden notes weigh double. Silence is not a
  wrong pitch.
- The normal video path converts no colors on the CPU. On macOS, keep the
  zero-copy path from CVPixelBuffer to Metal and its software fallback.
- Preparing media never blocks the UI thread. Bound memory and threads, drop
  stale work, and keep fading media alive until it is safe to free.
- Decide platform behavior in `rsing-platform`. The exceptions are the
  VideoToolbox path in `rsing-video` and the full-screen key in `rsing-bin`.
- Use the embedded fonts and the theme colors. No system fonts, emoji or fixed
  colors in the UI.

## Workflow

- Make small changes that can be checked on their own, and keep the tests green.
- Look at `git status` first. Keep changes that are not yours.
- Add a test for every bug you fix and every rule you add.
- Use synthetic fixtures only. Never commit real songs, covers, lyrics or videos;
  `Songs/` is for playing and is not tracked.
- Write code, comments, documents and commit messages in English. The two exceptions are
  `README.de.md` and `docs/help/de`: change them together with `README.md` and `docs/help/en`.
- Change both languages of `docs/help` together with what players see.
- Add a dependency only when it is really needed, and say why.
- Update the documents together with the behavior they describe.
- Dracanto is made with AI and says so. Keep the notices on the first pages of the
  game, in the READMEs, at the end of every document and in the film. A new
  document or picture gets one too.
- Commit and push only when you are asked to.

## Verify

Run the narrowest test first, then everything:

```sh
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release --workspace
```

Without the FFmpeg libraries, add `--exclude rsing-video --exclude rsing-bin` to
`test` and `clippy`.
Tests skip themselves when a GPU, an audio device or a codec is missing; a
skipped test proves nothing. Say what you could not check.

## macOS releases

For GitHub releases run `tools/release-macos.sh` as described in
[Development](docs/DEVELOPMENT.md#macos-releases-for-github). Require success
for both architectures and use the ZIPs and hashes from `target/packages/signed/`.
Never substitute local ad-hoc packages from `tools/build-macos.sh`.

## Useful commands

```sh
cargo run --release -p rsing-bin -- /path/to/songs
RSING_VIDEO_HWACCEL=none cargo run --release -p rsing-bin    # software video decoding
cargo run --release -p rsing-video --example bench -- video.mp4 [frames]
cargo run --release -p rsing-video --example bench_zc -- video.mp4 [frames]   # zero-copy
```

---

*This text was written with AI. See [Made with AI](README.md#made-with-ai).*
