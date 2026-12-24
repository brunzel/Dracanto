# Canti, the plush dragon

Canti is the host of the game. He was made for this project in Blender, with
scripts that AI tools wrote as directed by the author; the first version followed a
photo that the author took. No downloaded models, textures or motion data
were used. The files contain geometry, colors and animations only: no textures,
pictures or other media. They are under the [license of the game](../../../LICENSE).

| File | Content |
|---|---|
| `dragon.glb` | Geometry, colors and 17 animation clips |
| `clips.json` | Name of the mouth socket and the interval of the `fire` clip, in seconds, in which he breathes fire |

Both files are embedded in the program. They are generated; do not edit them by
hand. The editable source is `art/dragon/dragon.blend` (Blender 5.2). Export it
from the repository root:

```sh
blender --background art/dragon/dragon.blend --python tools/export-dragon.py
```

## Format

- glTF 2.0 binary with 22 nodes, 21 mesh parts and 21,890 triangles. The loader
  accepts at most 24,000 triangles and 24 clips.
- Canti faces -X, and +Y is up. The parts are rigid and move with their nodes;
  there are no skins and no textures.
- One matte material with vertex colors. The alpha value is a marker for the
  shader: 2 is the shining star at the tail, 0.5 excludes eyes and costumes from the
  rim light of the theme, 1 is everything else.
- `face_open`, `face_happy`, `face_closed` and the microphone `prop_mic` appear
  and disappear by a scale track with STEP interpolation. Hidden is 0.001,
  because the loader rejects 0.
- `costume_<theme>` is drawn only while that theme is active.
- `mouth_socket` is the point where fire leaves the mouth.

`docs/CANTI.md` describes the clips, the export and the contract with the
renderer.

---

*This text was written with AI. See [Made with AI](../../../README.md#made-with-ai).*
