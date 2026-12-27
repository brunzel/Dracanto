# Promotional films

All films are 1920 × 1080 at 60 frames per second, in English and with German menus and captions.

| Film | German | Posters | What it shows |
|---|---|---|---|
| [`Dracanto.mp4`](Dracanto.mp4) | [`Dracanto-de.mp4`](Dracanto-de.mp4) | [`poster.jpg`](poster.jpg), [`poster-de.jpg`](poster-de.jpg) | the game in version 1.0, in one minute |
| [`Dracanto-editor.mp4`](Dracanto-editor.mp4) | [`Dracanto-editor-de.mp4`](Dracanto-editor-de.mp4) | [`poster-editor.jpg`](poster-editor.jpg), [`poster-editor-de.jpg`](poster-editor-de.jpg) | the song editor and duets in 78 seconds |

Making the first film also makes the pictures in [`docs/screenshots`](../docs/screenshots).

**The films and their posters are made with AI:** the program they show, the music, the lyrics, the
singing voices, the pictures and the films themselves. The films say so at the beginning, at the end
and in the data of the file. Please keep that when you show them somewhere, say it beside a poster
too, and switch on the label for AI content if the site has one.

Everything in the films is made by this repository:

| File | What it does |
|---|---|
| `make_songs.py` | composes and synthesizes 15 songs, with charts, lyrics, covers and a video |
| `make_duet.py` | does the same for "Two Lanterns High", a duet, and adds a draft of its chart with mistakes |
| `../crates/rsing-bin/src/promo_film.rs` | runs the real game with synthetic singers and films it in real time |
| `../crates/rsing-bin/src/editor/promo.rs` | presses the keys and moves the mouse in the film about the editor |
| `make_film.sh` | runs all of them and adds the sound |

The music, lyrics, pictures, artists and names were invented by AI for this purpose, and they are under the
[license of the game](../LICENSE). The songs are also a good library for trying out the game:

```sh
python3 promo/make_songs.py target/songs
python3 promo/make_duet.py target/songs/Pop
cargo run --release -p rsing-bin -- target/songs
```

"Two Lanterns High" is there twice: as a duet, and as a draft with mistakes for trying out the editor.

## Making them again

```sh
promo/make_film.sh            # both films in both languages
promo/make_film.sh editor     # only the one about the editor, or "game"
```

It needs a GPU, an audio output, FFmpeg with libx264, and Python 3 with NumPy. `RSING_PYTHON` names
another Python; the one inside Blender has NumPy.

The cuts of the first film are on the bars of "Dragonlight" (120 beats per minute, so a bar takes two
seconds). In the film about the editor, only the scenes with singing or playing keep to the time of
"Two Lanterns High". Whatever is sung or played is filmed at the position of the song that the film
has at that moment. That keeps notes, lyrics and sound together.

In the film about the editor, every key goes through the real keyboard code, and the film shows the
keys that the table of shortcuts has for the command, named as on Windows. What the editor plays in
addition to the song, such as the clicks on the notes, is recorded and mixed with the song. The draft
of the chart has wrong pitches, a note that is too short and not golden, a typing error and a wrong
VideoGap, so that there is something to correct.

## The players in the READMEs

GitHub plays a video in a README only when it was attached to an issue or a comment, and on the free
plan it may have 10 MB at most. The players therefore show the films in smaller versions
(1280 × 720) that are attached to the [first issue](https://github.com/brunzel/Dracanto/issues/1). For
a new film, make small versions, attach them there and put their addresses into both READMEs. The
bitrate depends on the length: 1080k fits the film of 61 seconds, 860k the one of 78 seconds.

```sh
for pass in 1 2; do
    ffmpeg -y -i promo/Dracanto.mp4 -vf scale=1280:-2 -c:v libx264 -b:v 1080k -maxrate 3000k -bufsize 6000k \
        -pass $pass -passlogfile target/small -c:a aac -b:a 128k -movflags +faststart target/small.mp4
done
```

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
