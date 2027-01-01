# Development

How to build Dracanto from source, test it, export pictures of its screens and work
on video decoding. The structure of the code and the reasons behind it are in
[ARCHITECTURE.md](ARCHITECTURE.md), everything for players is in [GUIDE.md](GUIDE.md).

The game is called Dracanto; its crates, its program file (`rsing`) and its environment
variables (`RSING_*`) carry the technical name `rsing`.

## Requirements

| What | Why |
|---|---|
| [Rust](https://rustup.rs) 1.89 or newer | the lowest version that all dependencies accept |
| C compiler | builds the bundled SQLite |
| FFmpeg libraries with headers | video decoding; the game does not build without them |
| `libclang` | generates the bindings of FFmpeg, and on Linux those of Video4Linux |
| `pkg-config` | finds FFmpeg, ALSA and libudev on macOS and Linux |
| ALSA headers | sound and microphones on Linux |
| libudev headers | game controllers on Linux |
| Metal, Vulkan or Direct3D 12 driver | runs the game and the GPU tests |
| `ffmpeg` command with x264, LAME and AAC encoders | optional; creates the clips for the media tests |
| Python 3 | optional; the scripts in `tools/` |

Dracanto is built against FFmpeg 7.1 (release packages) and FFmpeg 9 (Homebrew).
Older versions are untested.

### macOS

```sh
xcode-select --install          # compiler and libclang
brew install pkgconf ffmpeg
cargo build --release -p rsing-bin
```

### Linux

Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config clang libclang-dev libasound2-dev libudev-dev \
    libavformat-dev libavcodec-dev libavutil-dev libswscale-dev \
    libxkbcommon-x11-0 mesa-vulkan-drivers ffmpeg
cargo build --release -p rsing-bin
```

`libxkbcommon-x11-0` is loaded when the game starts under X11, so a missing library
does not show up while building. With an NVIDIA card, the driver of the vendor replaces
`mesa-vulkan-drivers`.

If the distribution has an FFmpeg older than 7.1, build one next to it (needs `nasm`
on x86):

```sh
# in the unpacked source of FFmpeg 7.1
./configure --prefix="$HOME/ffmpeg-7.1" --enable-shared --disable-static \
    --disable-programs --disable-doc
make -j"$(nproc)" && make install

# in the Dracanto repository
export FFMPEG_DIR="$HOME/ffmpeg-7.1"
export LD_LIBRARY_PATH="$FFMPEG_DIR/lib"
cargo build --release -p rsing-bin
```

### Windows

1. Visual Studio Build Tools with the workload "Desktop development with C++".
2. Rust with the MSVC toolchain, the default of rustup on Windows.
3. LLVM, for `libclang`: `winget install LLVM.LLVM`.
4. FFmpeg as a **shared** build with headers and import libraries. The folder must
   contain `include`, `lib` (with `avcodec.lib` and others) and `bin` (with the DLLs).
   <https://ffmpeg.org/download.html> links to such builds.

In PowerShell, with the folders of your computer:

```powershell
$env:FFMPEG_DIR = "C:\ffmpeg"
$env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
$env:PATH = "$env:FFMPEG_DIR\bin;$env:PATH"
cargo build --release -p rsing-bin
```

Windows looks for the FFmpeg DLLs on `PATH` or beside `rsing.exe`. Instead of
`FFMPEG_DIR`, FFmpeg from [vcpkg](https://vcpkg.io) works as well
(`vcpkg install ffmpeg:x64-windows`, with `VCPKG_ROOT` set).

### How the build finds FFmpeg

The crate `ffmpeg-sys-next` looks in this order and takes the first hit:

1. `FFMPEG_DIR`: a folder with `include` and `lib`
2. vcpkg (Windows with MSVC only)
3. `pkg-config`; `PKG_CONFIG_PATH` adds folders to its search

The libraries are linked dynamically. With `FFMPEG_DIR`, the system must also find them
when the game starts: `LD_LIBRARY_PATH` on Linux, `PATH` on Windows.

### Working without FFmpeg

Only `rsing-video` and `rsing-bin` need FFmpeg. The other crates build and test without
it, which is enough for work on the song format, scoring, audio, library or interface.
On Linux they still need `libclang`, for the cameras:

```sh
cargo test --workspace --exclude rsing-video --exclude rsing-bin
```

## Running the game

```sh
cargo run --release -p rsing-bin -- "/path/to/your/songs"
```

The song folder is, in this order: the first folder of the command line, `RSING_SONGS`,
`~/Music/Dracanto` in the macOS app, `Songs` in the current folder, or `Songs` beside the
program. More folders on the command line and those of the settings are searched as well.
`Songs/` is ignored by Git. Never commit songs, covers or videos that you did not create for
this project.

Options of the command line come before the environment variables, and those before the
settings:

| Option | Effect |
|---|---|
| `--songs FOLDER` | a song folder, the same as a folder without an option |
| `--fullscreen`, `--windowed` | starts in full screen or in a window |
| `--language CODE` | language for this start; the settings keep theirs |
| `--data FOLDER` | own place for settings, statistics, playlists and themes; it is created if it is missing |
| `--help`, `--version` | print a text and end |

`--option=value` works too, and `--` ends the options. A mistake ends the program with the
code 2. With `--data` you can try something without touching your own scores:

```sh
cargo run -p rsing-bin -- --data target/try "/path/to/your/songs"
```

The first release build takes a while because it optimizes across crates. A debug build
(`cargo run -p rsing-bin`) starts sooner, but it is no measure of speed. On macOS, a camera that
refuses a setting can end a debug build; a release build shows a message instead.

For phones, the game takes the address of this computer by which it reaches the network. With several
networks that may be the wrong one: `RSING_PHONE_ADDRESS` sets another. A build script of `ring`, for the
encrypted connection, needs a C compiler.

On macOS, the permissions for microphone and camera belong to the program that starts the
game. From a terminal, that is the terminal.

## Tests and checks

Run these before a pull request:

```sh
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release --workspace
```

Songs in tests are synthetic: either written in the test or stored in `fixtures/songs`.
`fixtures/golden` holds expected results for the parser, for beat times and for pitch
detection. `crates/rsing-library/tests/fingerprints.rs` holds the fingerprints that Dracanto 1.0
gives to solo charts. Do not adjust them to a new parser: players would lose their scores.

No test that runs by itself opens an audio device. Its place takes `rsing_audio::Bench`,
from which a test fetches the samples itself. The feature `bench` turns it on for the tests
of other crates.

Tests that find no GPU, no hardware decoder or no `ffmpeg` command return early and count
as passed. This shows them:

```sh
cargo test --workspace -- --nocapture 2>&1 | grep -E 'skipping|skipped:|SKIP|no GPU'
```

On Linux with an NVIDIA card, run the tests that draw with `-- --test-threads=1`. The driver can
hang or crash when several of them create a Vulkan device at the same time. The game has one.

An `ffmpeg` command without the encoders `libx264`, `libmp3lame` and `aac` is worse than
none: the clips cannot be created and the tests fail.

### Tests that run on request

Tests that need a device or a song library, take long or only measure are marked
`#[ignore]`. Run them one at a time by name. `--ignored` for the whole workspace also
starts the exporters: those fail without their variables, and `export_app_icon` writes new
files to `packaging/icons`.

| Test | Needs | Command after `cargo test --release` |
|---|---|---|
| Default microphone opens and delivers sound | microphone and permission | `-p rsing-platform live_default_input -- --ignored --nocapture` |
| Audio output opens and closes many times, and the editor restarts what it plays (silent) | audio output | `-p rsing-audio --test device_stress -- --ignored --nocapture` |
| Song start and end hand media over without blocking | audio output, `RSING_TEST_SONGS` | `-p rsing-bin song_start_and_end -- --ignored --nocapture` |
| An evening of Open Mic with simulated phones or a browser on this computer | audio output, `RSING_TEST_SONGS`, `RSING_EVENING_SECONDS` (60), `RSING_EVENING_ROUNDS`, `RSING_EVENING_THEME` | `-p rsing-bin an_evening_with_phones -- --ignored --nocapture` |
| Charts keep their bytes and read the same in editor and game | `RSING_TEST_SONGS` | `-p rsing-format --test doc_agreement -- --ignored --nocapture` |
| Both parts of every duet can reach 10,000 points | `RSING_TEST_SONGS` | `-p rsing-ui --test duets -- --ignored --nocapture` |
| Delay suggestion on real melodies | `RSING_TEST_SONGS` | `-p rsing-scoring --test delay_fit -- --ignored --nocapture` |
| Canti animates in real time at 1080p | GPU; `RSING_MODEL_SOAK_SECONDS` (1 to 600, default 10) | `-p rsing-bin model_test_soak -- --ignored --nocapture` |
| 100 rounds through all languages, without changed pixels or growing caches | GPU | `-p rsing-ui localization_gpu_language_cycle_soak -- --ignored --nocapture` |
| Time to draw the singing screen | GPU | `-p rsing-bin measure_gameplay_draw_time -- --ignored --nocapture` |
| Time to draw the song selection with 5,000 songs | GPU | `-p rsing-bin measure_song_select -- --ignored --nocapture` |
| Time to scan 3,000 songs | | `-p rsing-library --test scanner -- --ignored --nocapture` |
| Statistics with 400,000 results | | `-p rsing-library benchmark_statistics -- --ignored --nocapture` |
| Statistics with 2,000 contests | | `-p rsing-library benchmark_contests -- --ignored --nocapture` |
| Loudness of a song of four minutes | | `-p rsing-audio loudness_cost -- --ignored --nocapture` |

The times of the search, the groups and the list with 20,000 invented songs come from
`cargo run --release -p rsing-ui --example song_list`.

`RSING_TEST_SONGS` is the absolute path of a song folder. For the test of song start and
end, the first song in it needs audio and video. The tests only read the folder.

## Pictures of the screens

The exporters draw the real screens into PNG files, without a window and with invented
songs, names and results. Use them to check layout, languages and themes after a change
of the interface. They need a GPU and fail without one.

A new part of a screen needs a scene here. The settings have one scene per category
(`settings-…`), the pages of cards have `sing-menu…` and `party-menu…`, a saved game has
`saved-game…`, Teams have the other `party-…`, and note sheets per singer have `own-…`.

Give absolute output folders: Cargo runs tests in the folder of their crate.

```sh
RSING_SCENE_OUTPUT="$PWD/target/scenes" RSING_SCENE_LANGUAGE=de RSING_SCENE_FILTER=songs \
    cargo test --release -p rsing-bin export_starlight_scenes -- --ignored --nocapture
```

| Exporter (all in `rsing-bin`) | Output variable | Shows |
|---|---|---|
| `export_starlight_scenes` | `RSING_SCENE_OUTPUT` | menus, settings, microphones, players, song selection with its lists, Challenge, Teams, Medley, singing, results, dialogs |
| `export_singing_scenes` | `RSING_SING_OUTPUT` | the singing screen at chosen moments of a round with simulated voices |
| `export_karaoke_scenes` | `RSING_SCENE_OUTPUT` | Karaoke: song selection, title, lyrics of one and two parts, breaks and the pause, drawn by the whole program |
| `export_editor_scenes` | `RSING_EDITOR_OUTPUT` | the song editor with all kinds of notes, dragging, messages, questions and its help |
| `export_motion_scenes` | `RSING_MOTION_OUTPUT` | several moments of one animation |
| `export_stats_scenes` | `RSING_STATS_SCENES` | statistics and player profiles |
| `export_model_test_scenes` | `RSING_MODEL_OUTPUT` | Canti: every clip, the views around him and the page "Meet Canti" |

Options, all optional:

| Variable | Exporter | Value |
|---|---|---|
| `RSING_SCENE_LANGUAGE` | starlight, singing, karaoke, motion, editor | language code, default `en` |
| | stats | language code, default all languages |
| `RSING_SCENE_FILTER` | starlight, stats | beginning of the scene name (starlight also accepts comma-separated prefixes), `loading-and-errors`, or `acceptance` for the set of `tools/localization-scenes.py` |
| | starlight | also `branding`, `dialogs` or `medley-session` |
| | singing | parts of scene names, separated by commas, such as `golden,duel`; `duet` selects everything with two parts |
| | editor | whole scene names, separated by commas, such as `editor-text,editor-leave` |
| | karaoke | a part of the scene names, such as `duet` |
| `RSING_SCENE_THEME` | starlight, singing, karaoke, editor, stats | theme, default `starlight` |
| `RSING_SCENE_SIZES` | singing, editor, Starlight, statistics | `WIDTHxHEIGHT`, separated by commas. Starlight and statistics filter their supported resolutions. |
| | starlight | a selection of `1280x720,1920x1080,2560x1440`, default all three |
| | karaoke | one size, default `1280x720` |
| `RSING_SCENE_MASCOT` | starlight, stats | adds a visit of Canti at this second, such as `1.5` |
| `RSING_SCENE_PAD` | starlight | `xbox`, `playstation` or `other`: the hints name the buttons of this gamepad; needed for the scene `letters` |
| `RSING_SCENE_SHEETS` | singing, motion | `own`: every singer has a note sheet |
| `RSING_SCENE_ANTIC` | starlight, stats | what he does: `fly`, `walk`, `swoop`, `bob`, `count`, `jump`, `bow`, `nod`, `peek`, `stumble`, `sneeze`, `chase`, `sleep`, `wake`, `guitar`, `lap`; anything else is the fire trick |
| `RSING_SCENE_MASCOT_LEFT` | starlight, stats | set: he comes from the left |
| `RSING_MODEL_CLIP` | model | beginning of the scene name, such as `walk`, `view-` or `language-de` |
| `RSING_MODEL_THEME` | model | theme and costume, default `starlight` |

The themes are `starlight`, `aurora`, `afterglow`, `warm_sand`, `sage`, `midnight` and
`retro_blue`.

### Animations

`tools/motion-scenes.py` runs `export_motion_scenes` for every combination of its options:

```sh
python3 tools/motion-scenes.py --cases countdown,pause --modes normal --languages en,de \
    --sizes 1280x720
```

| Option | Values | Default |
|---|---|---|
| `--cases` | see below | `focus,modal,carousel,stage,countdown,run-up,pause,gameplay,results4,canti` |
| `--modes` | `reduced`, `normal`, `vivid` | `normal,vivid` |
| `--languages` | language codes | `en,de` |
| `--sizes` | `WIDTHxHEIGHT` | `1280x720,1920x1080,2560x1440` |
| `--theme` | one theme | `starlight` |
| `--players` | 1 to 6 singers | 4 |
| `--output` | folder | `target/stage-motion/scenes` |
| `--debug` | uses a debug build | release build |

Cases:

- Menus and selection: `focus`, `buttons`, `modal`, `settings`, `canti-ask`, `alone` (without Canti),
  `profile`, `stage`, `covers`, `carousel`, `browse`
- Singing: `countdown`, `countdown-long`, `countdown-bare`, `medley-countdown`,
  `medley-loading`, `medley-next`, `medley-lead`, `run-up`, `pause`, `pause-long`, `pause-medley`,
  `pause-muted`, `pause-phone`, `gameplay`
- Duets: `duet-countdown`, `duet-named` (the chart names both singers), `duet-paused`,
  `duet-run-up`. `RSING_SCENE_PARTS` says who sings which part, one digit per singer: with
  `--players 4`, `1112` puts three singers on part 1. Without it they take turns.
- Results: `results1` to `results6`, `results-long`, `results-zero`, `results-perfect`,
  `results-delay`, `results-video`, `medley`, `canti`; for duets `duet-results` and
  `duet-results-named`, also with `RSING_SCENE_PARTS`: `11` is a contest, `12` is none

The file names contain case, mode, language, size and time. `manifest.json` lists all
frames. Its times describe the export and are no benchmark.

Without the script, the exporter reads `RSING_MOTION_CASE`, `RSING_MOTION_MODE`,
`RSING_MOTION_SIZES`, `RSING_MOTION_THEME`, `RSING_SCENE_LANGUAGE` and
`RSING_SCENE_PLAYERS`.

### All languages

`python3 tools/localization-scenes.py` exports a selection of the screens in 21 languages
and three sizes to `target/localization`. [LOCALIZATION.md](LOCALIZATION.md) says what to
look for and how to export a single language.

### Help and wiki

The game embeds the pages in `docs/help/{en,de,es,fr}` at build time.
The same pages can also be exported as a wiki.

- **A new page** needs a file in all four languages and its name in `GROUPS` in
  `crates/rsing-ui/src/help/pages.rs`.
- **A new row of the settings** needs a heading in each `settings.md`, with
  `<!-- id: Row -->` above it. A new category has `<!-- id: Category-Name -->`.
- **A new key** needs a row in `crates/rsing-ui/src/help/keys.rs` and in each `keys.md`.
- **A new screen** needs an arm in `help::page_for` and its own keyboard actions in
  `crates/rsing-bin/src/help`. Opening help captures the current screen before a song
  pauses. The controller column uses the input mapping and the actions menu.
- Keep the column positions of the shortcut tables independent of the labels and button
  symbols. `rsing-ui/src/help/layout.rs` sets their widths for the entire help window.

`cargo test -p rsing-ui help` finds what is missing, dead links and signs that the fonts lack.

```sh
python3 tools/help-pictures.py                 # all pictures of the help, needs a GPU
python3 tools/help-pictures.py --only singing
python3 tools/help-pictures.py --language fr --only singing
python3 tools/build-wiki.py ../Dracanto.wiki   # a folder outside of this repository
```

`help-pictures.py` exports scenes and puts numbered marks on them. Scenes and places of the
marks are in `docs/help/pictures.json`. Look at every new picture, because a mark belongs to
a text. `--stills` takes finished screenshots from a folder instead. `build-wiki.py`
writes the pages, the start page and the sidebar. It deletes and uploads nothing.

### App icon

This renders the icons in `packaging/icons` from Canti's model:

```sh
cargo test --release -p rsing-bin export_app_icon -- --ignored
```

## Diagnostics

| Variable | Effect |
|---|---|
| `RSING_FRAME_STATS=1` | once per second `[frame]` with frames per second and drawing times; `[phases]` with the steps of a change of screen |
| `RSING_VIDEO_HWACCEL=none` | decodes videos in software; see [Hardware video decoding](#hardware-video-decoding) |
| `RSING_MODEL_TEST=1` | opens "Meet Canti" at once, with default settings, without songs, and saves no settings |
| `RSING_MIC_FILTER=0` | Linux: offers every ALSA input instead of real capture devices only |
| `RSING_AUDIO_OUTPUT=<sink>` | Linux: plays to this PulseAudio or PipeWire sink; `default` keeps the system default |
| `RSING_FULLSCREEN=1` or `0` | starts in full screen or in a window |
| `RSING_THEMES=<folder>` | reads themes from this folder only |
| `RSING_CAMERA=test` | shows a moving test picture instead of all cameras; no device is opened |
| `RSING_RECORDINGS=<folder>` | writes recorded voices into this folder, whatever the settings say; without it, they go to the folder of the settings or to `Dracanto` in Music |

The game reports problems with media, devices and settings on standard error. Start it
from a terminal to see them. A release build on Windows has no console: start it with
`rsing.exe 2> log.txt` and read the file. The start also names every game controller that is
found, and which signs it has.

## Benchmarks

The examples of `rsing-video` measure decoding with a video of your choice. The number of
frames is optional and 240 by default.

```sh
cargo run --release -p rsing-video --example bench -- video.mp4 1000
cargo run --release -p rsing-video --example bench_zc -- video.mp4 1000
cargo run --release -p rsing-video --example bench_many -- 6 240 one.mp4 two.webm
```

- `bench`: how long opening takes and milliseconds per frame, first with hardware decoding if
  possible, then in software. Each line names the decoder. Then it opens the video once more
  and compares the pictures of both, except on macOS, where they stay on the graphics card.
- `bench_zc`: decoding, transfer to the GPU and drawing together, and how many frames
  reached the GPU without a copy.
- `bench_many`: opens as many videos at once as the first number says, going round the named
  files, and decodes the second number of frames from each. It names the decoder, the opening
  time and the speed of every video, then compares the pictures with software. Some drivers
  only fail when several videos start together.

### Vocal separation

Use **Settings → Sound → Vocal separation** to install weights in
`models/htdemucs.safetensors` under the profile directory. The default HTTPS URL and
SHA-256 are in `rsing-stems/src/model.rs`. A profile can set `demucs_url` to a mirror.
The switch `demucs` defaults to false. The model and `backing-cache/` are local data.
The cache contains audible instrumental tracks. Close the game before deleting either.
For isolated measurements without audio output, run

```sh
cargo run --release -p rsing-stems --example stem_bench -- MODEL.safetensors AUDIO
```

Append `trial` to exercise the settings benchmark and A/B switching without playback.
Append `baseline`, `cold` or `cached` and a dedicated cache directory for separate processes.
The reported lead measures block availability, including model startup. The in-game benchmark
excludes model loading and bypasses the cache. Only the Benchmark action runs it. The profile
stores the last completed `demucs_benchmark` with `speed` and `load_seconds`. Preview samples
live only in the open panel. Use a release build for timings.
The network test is opt-in and writes only to a temporary directory.

```sh
cargo test -p rsing-stems official_model -- --ignored
```

## Hardware video decoding

`rsing-platform/src/hwaccel.rs` lists the device types of each system in order of
preference. `rsing-video` tries those that the linked FFmpeg contains, and decodes in
software if none works.

| System | Device types | Way to the GPU |
|---|---|---|
| macOS | `videotoolbox`, for H.264 only | shared with Metal, no copy |
| Windows | `d3d11va`, `dxva2`, `qsv`, `cuda`, `vulkan` | copy through main memory |
| Linux | `cuda`, `vaapi`, `vdpau`, `drm`, `vulkan` | copy through main memory |
| NVIDIA Jetson | `jetson` | copy through main memory |

The shader converts the colors on every system; the CPU only repacks rare pixel formats.
The FFmpeg of the macOS package contains `videotoolbox`, that of the Windows packages
`d3d11va` and `dxva2`, and that of the Linux packages `cuda` and `vulkan`. FFmpeg opens these two
drivers at run time, so the package starts without them as well. `vaapi` is not in it, because
FFmpeg links its library directly and would not start without it.

`jetson` is no device type of FFmpeg. The driver of the Xavier NX (L4T R35) and the Orin NX (R39)
has neither the decoder interface of CUDA nor that of Vulkan. NVIDIA's element for GStreamer,
`nvv4l2decoder`, does reach the video chip, so `crates/rsing-video/src/jetson.rs` sends the packets
through a GStreamer pipeline. The game opens GStreamer at run time, on a Jetson only. It needs the
packages `nvidia-l4t-gstreamer` and `gstreamer1.0-plugins-base`; without them software decodes.
The chip gets H.264, HEVC, VP8 and VP9 with 8 bits. AV1 is not connected yet, although the Orin NX
could decode it. These videos go to software:

- **Interlaced ones, and AVI files**, whose packets do not say when a picture is shown.
- **Widths that are no multiple of 4**, such as 854. JetPack 5 cannot copy these pictures and hands
  over old memory without an error.
- **H.264 that starts at a key picture other than IDR**, which only happens after a jump in a file
  with open groups of pictures or in a cut one. The chip would show nothing until the next IDR.

Six videos in 1080p at once run at 99 frames per second each on the Xavier NX, where software
manages 19, and at 79 on the Orin NX.

`RSING_VIDEO_HWACCEL` replaces the list with your own, separated by commas, such as
`vaapi` or `dxva2,cuda`. `none` turns hardware decoding off, `auto` is the default. The
variable comes before the setting **Hardware video decoding**.

Rules that the code follows:

- **A device has to prove itself.** Creating it can succeed although decoding fails, and
  some drivers hang. So the first 30 frames are decoded on a separate thread with a limit
  of five seconds. The game keeps these frames, so nothing is decoded twice.
- **The pictures must come from the device.** If a driver cannot decode a file, FFmpeg goes on in
  software and reports no error, and with a device it has only one thread. The first picture
  shows this. Then the next device type is tried, and at last software with several threads.
- **CUDA and Vulkan stay open.** Creating them takes 0.1 and 0.8 seconds, too long for the
  previews of the song selection. The first video opens the device, and the others share it
  until the program ends or a video fails with it.
- **A broken device is tried once.** If the device itself fails or hangs, it stays off until
  the game ends. If a file may be the reason, the device stays in use until three different
  files in a row have failed. An unsuitable codec does not count at all. After three files of
  a codec that came from software, the device is no longer asked for this codec.
- **Only H.264, HEVC, VP8, VP9 and AV1 go to the graphics card.** Their pictures are defined
  to the bit. With MPEG-1, MPEG-2 and MPEG-4 every chip rounds in its own way, and the
  processor decodes such small videos in less time than copying the pictures back takes.
- **VideoToolbox decodes H.264 only.** Its HEVC session can hang inside the system, where
  the game cannot stop it. The software decoder handles HEVC.
- **Hardware decoders run with one thread**, because frame threads and VideoToolbox can
  block each other. Software takes half of the processor cores, at most four.
- **macOS shares pictures without a copy** if they are 8-bit NV12. Others, such as 10-bit
  video, are copied. If Metal refuses a picture, the game says so once and copies from
  then on.
- **A shared picture stays alive until the GPU has drawn it.** Otherwise the decoder
  writes the next frame into the same memory.

### Adding a device type

1. Add its FFmpeg name to `preferred_by_os` in `crates/rsing-platform/src/hwaccel.rs`.
   FFmpeg says which codecs it decodes and in which pixel format, see `decoder_for` in
   `crates/rsing-video/src/hwaccel.rs`. Decoders that FFmpeg offers as a codec of its own,
   such as V4L2 M2M on ARM boards, have no device type and need another way through
   `VideoDecoder::open_inner`.
2. Restrict it to certain codecs in `codec_enabled` if necessary.
3. Enable it in the FFmpeg that you link. The scripts for the packages switch off
   everything they do not name (`--disable-autodetect`).
4. Compare it with the software decoder: `RSING_VIDEO_HWACCEL=<type>` with `bench`. Then
   play in the game: quick changes in the song selection, the end of a video, a damaged
   file, several songs in a row.

This gives the way through main memory. To avoid the copy, `VideoDecoder::zero_copy_frame`
has to return a frame that holds the surface of the decoder, and `VideoRenderer` has to
import it: Direct3D 11 textures through shared handles into Direct3D 12, VAAPI through
DMA-BUF and CUDA through external memory into Vulkan. None of these exists yet. Keep the
copy as fallback, and add a test like `crates/rsing-video/src/zero_copy_tests.rs`, which
compares the picture with that of the software decoder.

## Release packages

Each platform script builds FFmpeg 7.1.3 from its official source archive and checks
the checksum. Use `target/packages/signed/` for **both macOS release ZIPs** and
`target/packages/` for Linux and Windows.

| Script | Result | Runs on | Needs |
|---|---|---|---|
| `tools/release-macos.sh` | `Dracanto-<version>-macos-{arm64,x64}.zip` | Apple Silicon, macOS 14+ | Rust, Xcode, Developer ID and Keychain profile (below) |
| `tools/build-windows.sh x64` | `Dracanto-<version>-windows-x64.zip` | macOS, Linux | Rust, Zig, `cargo-zigbuild`, LLVM |
| `tools/build-windows.sh arm64` | `Dracanto-<version>-windows-arm64.zip` | macOS, Linux | the same |
| `tools/build-linux.sh x64` | `Dracanto-<version>-linux-x64.tar.gz` | everywhere | Docker |
| `tools/build-linux.sh arm64` | `Dracanto-<version>-linux-arm64.tar.gz` | everywhere | Docker |
| `tools/build-linux.sh jetson-r35` | `Dracanto-<version>-linux-jetson-r35.tar.gz` for Xavier NX, JetPack 5 | everywhere | Docker |
| `tools/build-linux.sh jetson-r39` | `Dracanto-<version>-linux-jetson-r39.tar.gz` for Orin NX, JetPack 7 | everywhere | Docker |

All of them belong to every release. `tools/build-linux.sh` without a name builds the four Linux
packages one after the other, and `--test` runs the tests in each container.

The Intel package for the Mac needs `rustup target add x86_64-apple-darwin`. Rosetta runs
it on Apple Silicon, but shows neither the graphics nor the speed of an Intel Mac.

The tools for the Windows packages, on a Mac with Homebrew:

```sh
brew install zig llvm
cargo install cargo-zigbuild
rustup target add x86_64-pc-windows-gnullvm aarch64-pc-windows-gnullvm
```

Zig brings the Windows headers and import libraries, so no Windows SDK is needed.
`RSING_LLVM_BIN` names the folder of the LLVM tools if the script does not find them,
and `RSING_BUILD_JOBS` limits the number of compilers that run at the same time.

What every package contains:

- the game, its FFmpeg libraries and a `README.txt` from `packaging/`,
- the folder `licenses`; `tools/third-party-licenses.py` collects the texts of all Rust
  crates,
- the source code of FFmpeg and how it was configured, which the LGPL asks for.

The Windows program must also start on Windows N, which has no Media Foundation. So this has
to find nothing:

```sh
llvm-objdump -p Dracanto.exe | grep -i "DLL Name: mf"
```

The scripts stop when a file names a folder of the build computer or when a library is
missing. The Windows program is unsigned. Try every package on its system before
you publish it.

For a new version, change `version` in `Cargo.toml`, run `cargo check` to update
`Cargo.lock`, and add a section to [CHANGELOG.md](../CHANGELOG.md). README.md names the
files of the current version.

### macOS builds for local use

Run `tools/build-macos.sh arm64` or `tools/build-macos.sh x64` for one ad-hoc
ZIP in `target/packages/`. This path needs no developer account, never submits
the app to Apple and stays local even if signing variables are set.
The app remains under `target/macos-build-<arch>/stage/`.

### macOS releases for GitHub

Use your own [Developer ID Application certificate](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
with its private key in your login Keychain. Use a notary profile for the
same team. This workflow is separate from the Mac App Store.
Install Xcode with `notarytool` and `stapler` and prepare both Rust targets.
The macOS 14 requirement is for the build host's `syspolicy_check` only.

Once per Mac, list the valid identities and create a Keychain profile if needed.
Choose your own profile name. Enter credentials only at the interactive prompts.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
security find-identity -v -p codesigning
xcrun notarytool store-credentials "MyNotaryProfile"
```

Set these two values in your shell. Copy the fingerprint printed before the
Developer ID Application name. Update it when you renew the certificate.
Keep credentials, certificates and private keys out of Git.

```sh
export RSING_MACOS_IDENTITY="replace with the 40-character fingerprint"
export RSING_NOTARY_PROFILE="MyNotaryProfile"
tools/release-macos.sh
```

The script checks the identity and profile, stages each architecture, signs
the FFmpeg libraries before the app and requests secure timestamps. It enables
the hardened runtime with microphone and camera access. It submits the app to
Apple, waits for `Accepted`, staples the ticket and packs the final ZIP. It
extracts that ZIP and checks the signature, ticket, Gatekeeper and distribution
policy before computing SHA-256. Run builds sequentially because they share staging
folders. The script does not publish to GitHub.

On failure, stop the release. There is no ad-hoc fallback. Older verified files
may still exist. For a rejection, find the submission ID in
`target/macos-build-<arch>/notary-result.json` and run
`xcrun notarytool log <id> --keychain-profile "$RSING_NOTARY_PROFILE"`.

After a successful run, use only the two matching ZIPs and their `.sha256`
files from `target/packages/signed/` for the Mac downloads and release notes.
Check the published downloads against those hashes. Test the packaging logic
offline with `tools/test-macos-release.sh`, which uses synthetic apps and
simulates Apple's services.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
