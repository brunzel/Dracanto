# Canti

Canti (pronounced "KAN-tee") is the dragon of Dracanto: a plush figure who stands upright and
sings into the microphone in his left paw. This document describes his model, when he moves, how
to change him, and what the program expects from him.

## Character

- Ember fabric with a cream belly, horns, ear fins, back spikes, two fangs and a shining star at
  the tail. The fabric has two tones because no single color stands out from every dark and light
  theme.
- **His fabric is the same in every theme.** A theme adds light only: the token `CANTI_GLOW` colors
  the rim light and the edge of the star. Without the token, a theme uses its accent color.
- **Each built-in theme has a costume:** star clip (Starlight), scarf (Aurora), hibiscus
  (Afterglow), top hat (Midnight), sun hat (Warm Sand), leaf crown (Sage), headphones (Retro Blue). Themes from YAML
  files have none.
- **The star at his tail is his mark.** Keep it when you change him.
- He is decoration. He never covers notes, lyrics or controls, and never changes the song time,
  points or stored data.

## Files

| File | Content |
|---|---|
| `art/dragon/dragon.blend` | Editable scene |
| `tools/export-dragon.py` | Motion of all clips, and the exporter |
| `assets/models/plush_dragon/dragon.glb` | Exported model, embedded in the program |
| `assets/models/plush_dragon/clips.json` | Mouth socket, start and end of the fire in seconds |
| `crates/rsing-render/src/scene3d/` | Loader, playback and GPU code |
| `crates/rsing-ui/src/mascot.rs` | When he appears, where he stands, which clip he plays |

## Budgets

The loader refuses a model beyond these limits. A small model loads fast and draws well on weak
graphics hardware.

| | Model | Limit |
|---|---:|---:|
| File size | 1.69 MB | 5 MiB |
| Triangles | 23,474 | 24,000 |
| Vertices | 12,128 | 60,000 |
| Nodes | 23 | 48 |
| Mesh parts | 22 | 32 |
| Clips | 18 | 24 |
| Tracks per clip | 51 | 144 |
| Fire particles | | 128 |

Not supported are skins, textures, morph targets, cubic tracks, transparent materials, external
buffers and required glTF extensions. Meshes need normals, and scales are uniform and above 0.

## Clips

`L` marks a loop. The others return to `idle`, except `sleep`, which holds its last pose. A change
of clip blends for 200 ms from the pose that is visible.

| Clip | Seconds | When it plays |
|---|---:|---|
| `idle` | 2.4 L | Resting on his place: main menu, song selection, singing |
| `bob` | 1.0 L | To the beat of a preview, in the chorus and in long rests |
| `walk`, `fly` | 1.2 L, 1.4 L | Visits that cross the screen |
| `fire` | 2.8 | Visits that singe an ornament |
| `count` | 3.0 | Count-in, in step with the numbers |
| `jump` | 2.0 | Streaks, a very good run, results from 8,000 points |
| `nod` | 2.0 | A chosen profile, results below 8,000 points |
| `bow` | 3.0 | After the reaction on the results screen |
| `peek` | 4.0 | Opening the main menu, visits |
| `stumble`, `sneeze`, `chase` | 3.0, 2.8, 4.0 L | Visits |
| `guitar` | 2.4 L | Long rests while singing, visits |
| `sleep`, `wake` | 4.0, 2.0 | 45 seconds without input in a menu, and the next input |
| `lap` | 4.0 L | The end of a Challenge |
| `sad` | 5.0 L | He asks whether he really has to go |

- **Beat.** `bob` takes its phase from the audio position, BPM and `#GAP`, never from a timer. The
  clip bounces twice in one loop. Charts often carry a multiple of the real tempo, so beside the song
  list the BPM is halved until he bounces at most 1.6 times per second (`preview_bob_phase`).
- **Singing.** With one or two singers he stands on the upper edge of the note sheet. With three
  or more he only jumps for streaks. At least 8 seconds lie between two reactions. The views
  **Notes and lyrics** and **Lyrics only** hide him.
- **Visits** happen on screens without a fixed place, 16 to 38 seconds apart. On the pages for
  singers he stays where no control is.
- **Reduced motion** shows one still pose on his fixed places and no visits.
- **General settings** use the same model and costume for the icons beside **Canti** and
  **Meet Canti**. They sample the idle clip at different times, independently of visits.
  Reduced motion holds their poses. Switching Canti off hides both icons.
- **He can be switched off** (`CantiPlace` in the settings), while singing or everywhere. `frame()`
  then returns nothing, so he costs no GPU time. Switched off everywhere, he is not named in any
  sentence either, except in the settings. In his own dialog he stands on its edge, in front of it.

## Nodes

```text
body
├── head ── jaw, mouth_socket, face_open, face_happy, face_closed, costume_*
├── front_left (arm) ── prop_mic
├── front_right (arm), back_left, back_right (legs)
├── wing_left, wing_right
├── tail ── tail_star
└── costume_aurora
```

- **He faces −X;** +Y is up and +Z points to the viewer. In `walk`, a raised foot swings to −X.
- **Eyes** are three nodes of which one is visible. A hidden node has the scale 0.001, since the
  loader refuses 0, and switches with STEP tracks.
- **`costume_<theme>`** is drawn only while that theme is active.
- **`prop_mic`** is hidden while both paws are busy or resting: `chase`, `guitar`, `sleep`, `wake`,
  `sad`.
- **`mouth_socket`** is where fire starts.
- **Vertex alpha is a marker** for the shader, not transparency: 2 is the shining star, 0.5 keeps
  the rim light away from eyes and costumes, 1 is everything else. The exporter sets it from the
  material names `Glow…`, `Button eyes`, `Eye gloss` and `Costume…`.

## Changing and exporting him

Shapes and colors live in the Blender scene. Motion lives in the script: `rig()` describes each
clip as leans, nods, arm directions and steps, and `figure()` turns them into node transforms.
Run this in the root of the repository (Blender 5.2):

```sh
blender --background art/dragon/dragon.blend --python tools/export-dragon.py
```

It writes `dragon.glb` and `clips.json` and saves the scene with the sampled poses. The same scene
always gives the same model. The script also

- turns closed shells whose faces point inward, which would be lit from the wrong side,
- lifts a pose whose feet would sink into the floor,
- stops if the model is too large, and prints its numbers.

A new or renamed clip also needs an entry in `CLIPS` (`rsing-render/src/scene3d/mod.rs`), in
`CLIP_LABELS` and `LABELS` (`rsing-ui/src/model_test.rs`), and a label in every language. The
tests of `rsing-render` check the exported model. Then recreate the app icons, which show him:

```sh
cargo test --release -p rsing-bin export_app_icon -- --ignored
```

## Rules for the renderer

- **A layer of its own.** The scene is drawn with 4x multisampling into a layer that is only as
  large as the drawn part, and blended over the finished screen.
- **Rigid parts only.** Each part follows its node. Solid parts are drawn first, fire after them.
- **Rects describe his feet.** `MASCOT_FLOOR` (0.94) is the height of his feet in a mascot rect,
  and he is about 0.7 rect heights tall. The rest is room for jumps and flames.
- **He turns past the viewer,** never with his back to the audience.
- **Outside the window** he is moved by the projection, since a viewport must stay inside its
  target.
- **One model for all screens.** A worker loads it once; the meshes on the GPU are shared.
- **Effects advance in steps of 1/120 second,** so fire looks the same at every frame rate.

## Looking at him in the game

**Settings → General → Meet Canti** plays every clip, with pause, slow motion, orbit and zoom. With
`RSING_FRAME_STATS=1`, it also shows the time of the clip, the number of triangles and the CPU time
per frame. To open this page directly, without songs, statistics and stored settings:

```sh
RSING_MODEL_TEST=1 cargo run --release -p rsing-bin
```

[DEVELOPMENT.md](DEVELOPMENT.md) describes the tests that write pictures of screens.

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
