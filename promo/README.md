# Promotional film

[`Dracanto.mp4`](Dracanto.mp4) shows the game in one minute, 1920 × 1080 at 60 frames per second.
[`Dracanto-de.mp4`](Dracanto-de.mp4) is the same film with German menus and captions.
[`poster.jpg`](poster.jpg) and [`poster-de.jpg`](poster-de.jpg) are pictures from them. Making the
film also makes the pictures in [`docs/screenshots`](../docs/screenshots).

**The film is made with AI:** the program it shows, the music, the lyrics, the singing voice, the
pictures and the film itself. It says so at the beginning, at the end and in the data of the file.
Please keep that when you show it somewhere, and switch on the label for AI content if the site has
one.

Everything in the film is made by this repository:

| File | What it does |
|---|---|
| `make_songs.py` | composes and synthesizes 15 songs, with charts, lyrics, covers and a video |
| `../crates/rsing-bin/src/promo_film.rs` | runs the real game with synthetic singers and films it in real time |
| `make_film.sh` | runs both and adds the sound |

The music, lyrics, pictures, artists and names were invented by AI for this purpose, and they are under the
[license of the game](../LICENSE). The songs are also a good library for trying out the game:

```sh
python3 promo/make_songs.py target/promo/Songs
cargo run --release -p rsing-bin -- target/promo/Songs
```

## Making it again

```sh
promo/make_film.sh
```

It needs a GPU, an audio output, FFmpeg with libx264, and Python 3 with NumPy. `RSING_PYTHON` names
another Python; the one inside Blender has NumPy.

The cuts are on the bars of "Dragonlight" (120 beats per minute, so a bar takes two seconds). Singing
is filmed at the position of the song that the film has at that moment. That keeps notes, lyrics and
sound together.

## The players in the READMEs

GitHub plays a video in a README only when it was attached to an issue or a comment, and on the free
plan it may have 10 MB at most. The two players therefore show smaller versions (1280 × 720) that are
attached to the [first issue](https://github.com/brunzel/Dracanto/issues/1). For a new film, make small
versions, attach them there and put their addresses into both READMEs:

```sh
for pass in 1 2; do
    ffmpeg -y -i promo/Dracanto.mp4 -vf scale=1280:-2 -c:v libx264 -b:v 1080k -maxrate 3000k -bufsize 6000k \
        -pass $pass -passlogfile target/small -c:a aac -b:a 128k -movflags +faststart target/small.mp4
done
```

---

*This text was written with AI. See [Made with AI](../README.md#made-with-ai).*
