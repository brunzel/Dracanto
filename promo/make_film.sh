#!/usr/bin/env bash
# Make the promotional film in English and German: promo/Dracanto.mp4 and
# promo/Dracanto-de.mp4 with their posters, and the pictures in docs/screenshots
# and docs/screenshots/de.
#
# Usage: promo/make_film.sh
#
# Needs a GPU, an audio output, ffmpeg with libx264, Rust, and Python 3 with
# NumPy (RSING_PYTHON names another Python, for example the one of Blender).
# Takes about ten minutes. Close other programs: the film is made in real time.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
python="${RSING_PYTHON:-python3}"
work="$root/target/promo"
export PYTHONDONTWRITEBYTECODE=1

for tool in cargo ffmpeg "$python"; do
    command -v "$tool" >/dev/null || { echo "Missing: $tool" >&2; exit 1; }
done
"$python" -c 'import numpy' || { echo "$python has no NumPy" >&2; exit 1; }
mkdir -p "$work"

# The songs are made once.
if [ ! -d "$work/Songs" ]; then
    "$python" promo/make_songs.py "$work/Songs.part"
    mv "$work/Songs.part" "$work/Songs"
fi

# The clock of the game needs an audio output, but nobody has to listen: the
# songs play 80 dB quieter while the game is filmed.
rm -rf "${work:?}/quiet"
cp -R "$work/Songs" "$work/quiet"
find "$work/quiet" -name song.mp3 | while IFS= read -r song; do
    ffmpeg -v error -nostdin -i "$song" -af volume=-80dB -c:a pcm_f32le "${song%.mp3}.wav"
    rm "$song"
    chart="$(dirname "$song")/$(basename "$(dirname "$song")").txt"
    sed 's/^#AUDIO:song.mp3/#AUDIO:song.wav/' "$chart" > "$chart.new"
    mv "$chart.new" "$chart"
done

song="$(find "$work/Songs" -path '*Dragonlight*' -name song.mp3)"

# film LANGUAGE NAME POSTER STILLS NOTICE
film() {
    mkdir -p "$4"
    # No themes of the person who films.
    RSING_THEMES="$work/no-themes" RSING_FILM_LIBRARY="$work/quiet" RSING_FILM_LANGUAGE="$1" \
        RSING_FILM_OUTPUT="$work/$2.mkv" RSING_FILM_STILLS="$4" \
        cargo test --release -p rsing-bin the_game_films_itself -- --ignored --nocapture
    local seconds
    seconds="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$work/$2.mkv")"
    ffmpeg -v error -y -i "$work/$2.mkv" -i "$song" -map 0:v -map 1:a \
        -af "atrim=0:$seconds,afade=t=out:st=$(awk "BEGIN {print $seconds - 3}"):d=3,loudnorm=I=-14:TP=-1.5" \
        -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
        -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
        -c:v libx264 -preset slow -crf 22 -profile:v high -c:a aac -b:a 192k -ar 48000 \
        -metadata title=Dracanto -metadata comment="$5" \
        -movflags +faststart "promo/$2.mp4"
    ffmpeg -v error -y -ss 26.6 -i "$work/$2.mkv" -frames:v 1 -vf scale=1600:-1 -q:v 3 "promo/$3.jpg"
    ls -l "promo/$2.mp4" "promo/$3.jpg"
}

film en Dracanto poster "$root/docs/screenshots" \
    "AI-generated: program, music, voices, pictures and film were made with AI."
film de Dracanto-de poster-de "$root/docs/screenshots/de" \
    "KI-generiert: Programm, Musik, Stimmen, Bilder und Film wurden mit KI erstellt."
