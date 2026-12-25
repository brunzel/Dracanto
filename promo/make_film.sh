#!/usr/bin/env bash
# Make the promotional films in English and German, with their posters.
#
# Usage: promo/make_film.sh [game|editor]     without a word it makes both
#
#   game    promo/Dracanto.mp4 and promo/Dracanto-de.mp4, and the pictures in
#           docs/screenshots and docs/screenshots/de
#   editor  promo/Dracanto-editor.mp4 and promo/Dracanto-editor-de.mp4, about
#           the song editor and duets
#
# Needs a GPU, an audio output, ffmpeg with libx264, Rust, and Python 3 with
# NumPy (RSING_PYTHON names another Python, for example the one of Blender).
# Takes about ten minutes a film. Close other programs: the films are made in
# real time.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
python="${RSING_PYTHON:-python3}"
work="$root/target/promo"
export PYTHONDONTWRITEBYTECODE=1

which="${1:-both}"
case "$which" in game | editor | both) ;; *)
    echo "Usage: $0 [game|editor]" >&2
    exit 1
    ;;
esac
for tool in cargo ffmpeg "$python"; do
    command -v "$tool" >/dev/null || { echo "Missing: $tool" >&2; exit 1; }
done
"$python" -c 'import numpy' || { echo "$python has no NumPy" >&2; exit 1; }
mkdir -p "$work"

# The songs are made once: make SCRIPT FOLDER
make() {
    if [ ! -d "$work/$2" ]; then
        "$python" "promo/$1" "$work/$2.part"
        mv "$work/$2.part" "$work/$2"
    fi
}

# The clock of the game needs an audio output, but nobody has to listen: the
# songs play 80 dB quieter while the game is filmed. quiet LIBRARY FOLDER...
quiet() {
    local library="$1" folder song chart
    shift
    rm -rf "${library:?}"
    mkdir -p "$library"
    for folder in "$@"; do
        cp -R "$folder/." "$library/"
    done
    find "$library" -name song.mp3 | while IFS= read -r song; do
        folder="$(dirname "$song")"
        ffmpeg -v error -nostdin -i "$song" -af volume=-80dB -c:a pcm_f32le "$folder/song.wav"
        rm "$song"
        for chart in "$folder"/*.txt; do
            sed 's/^#AUDIO:song.mp3/#AUDIO:song.wav/' "$chart" > "$chart.new"
            mv "$chart.new" "$chart"
        done
    done
}

# film TEST LIBRARY LANGUAGE NAME: the picture, and what the editor sounds like
film() {
    # No themes of the person who films.
    RSING_THEMES="$work/no-themes" RSING_FILM_LIBRARY="$2" RSING_FILM_LANGUAGE="$3" \
        RSING_FILM_OUTPUT="$work/$4.mkv" RSING_FILM_SOUND="$work/$4.f32" \
        cargo test --release -p rsing-bin "$1" -- --ignored --nocapture
}

# finish NAME SONG TITLE NOTICE POSTER SECOND [SOUNDS]: add the song and the
# sounds of the editor, and take the poster from this second.
finish() {
    local seconds fade song="[1:a]" sounds=() level="loudnorm=I=-14:TP=-1.5"
    seconds="$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$work/$1.mkv")"
    fade="afade=t=out:st=$(awk "BEGIN {print $seconds - 3}"):d=3,"
    if [ -n "${7:-}" ]; then
        sounds=(-f f32le -ar 48000 -ac 2 -i "$7")
        song="[1:a]aresample=48000[song];[song][2:a]amix=inputs=2:duration=first:normalize=0,"
        # That song ends by itself and is as loud as it should be; only its peaks with
        # a click are too loud.
        fade=""
        level="alimiter=limit=0.8:attack=2:release=60:level=false"
    fi
    ffmpeg -v error -y -i "$work/$1.mkv" -i "$2" ${sounds[@]+"${sounds[@]}"} -filter_complex \
        "[0:v]scale=out_color_matrix=bt709:out_range=tv,setparams=color_primaries=bt709:color_trc=bt709,format=yuv420p[v];${song}atrim=0:$seconds,${fade}${level}[a]" \
        -map '[v]' -map '[a]' -colorspace bt709 \
        -c:v libx264 -preset slow -crf 22 -profile:v high -c:a aac -b:a 192k -ar 48000 \
        -metadata title="$3" -metadata comment="$4" \
        -movflags +faststart "promo/$1.mp4"
    ffmpeg -v error -y -ss "$6" -i "$work/$1.mkv" -frames:v 1 \
        -vf scale=1600:-1:out_color_matrix=bt601:out_range=pc,format=yuvj420p -q:v 3 "promo/$5.jpg"
    ls -l "promo/$1.mp4" "promo/$5.jpg"
}

english="AI-generated: program, music, voices, pictures and film were made with AI."
german="KI-generiert: Programm, Musik, Stimmen, Bilder und Film wurden mit KI erstellt."
make make_songs.py Songs

if [ "$which" != editor ]; then
    song="$(find "$work/Songs" -path '*Dragonlight*' -name song.mp3)"
    quiet "$work/quiet" "$work/Songs"
    for language in en de; do
        if [ "$language" = de ]; then of="-de" pictures="/de" notice="$german"; else of="" pictures="" notice="$english"; fi
        RSING_FILM_STILLS="$root/docs/screenshots$pictures"
        export RSING_FILM_STILLS
        mkdir -p "$RSING_FILM_STILLS"
        film the_game_films_itself "$work/quiet" "$language" "Dracanto$of"
        finish "Dracanto$of" "$song" Dracanto "$notice" "poster$of" 26.6
    done
fi

if [ "$which" != game ]; then
    mkdir -p "$work/Duet"
    make make_duet.py Duet/Pop
    song="$(find "$work/Duet" -name song.mp3)"
    for language in en de; do
        if [ "$language" = de ]; then
            of="-de" title="Dracanto: Song-Editor und Duette" notice="$german"
        else
            of="" title="Dracanto: song editor and duets" notice="$english"
        fi
        # The editor saves the chart, so each film begins with a new copy.
        quiet "$work/quiet-duet" "$work/Songs" "$work/Duet"
        film the_editor_and_duets_are_filmed "$work/quiet-duet" "$language" "Dracanto-editor$of"
        finish "Dracanto-editor$of" "$song" "$title" "$notice" "poster-editor$of" 3 \
            "$work/Dracanto-editor$of.f32"
    done
fi
