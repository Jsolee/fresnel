#!/bin/sh
# Regenerate every image and video on the landing from site/scenes. Needs `cargo build --release` and ffmpeg.
# Captures (fresnel-*.png / .mp4) come from site/public/screens via `fresnel capture` / `fresnel record`.
set -e
cd "$(dirname "$0")/.."
F=./target/release/fresnel
M=site/public/media
C="$HOME/Movies/Fresnel/captures"
T=$(mktemp -d)
enc() { ffmpeg -v error -y -i "$1" -vf "scale=$3" -c:v libx264 -preset slow -crf "$4" -pix_fmt yuv420p -movflags +faststart -an "$2"; }
poster() { ffmpeg -v error -y -ss "$3" -i "$1" -frames:v 1 -vf "scale=$4" -q:v 4 "$2"; }

# hero: 120 frames of one turn, cropped to the middle 68 % (the rest is the page's own ink)
$F render site/scenes/web/turn.json "$T/turn.mp4" >/dev/null
rm -rf "$M/turn" && mkdir -p "$M/turn"
ffmpeg -v error -y -i "$T/turn.mp4" -vf crop=2040:1250:480:0 -q:v 6 -start_number 0 "$M/turn/%03d.jpg"

# the film
$F render site/scenes/keynote_fresnel.json "$T/film.mp4" >/dev/null
enc "$T/film.mp4" "$M/film.mp4" 720:1280 23
poster "$T/film.mp4" "$M/film-poster.jpg" 1.9 720:1280

# camera moves, 60 fps
mkdir -p "$M/moves"
for m in reveal orbit push dolly-zoom spiral whip; do
  $F render "site/scenes/web/move_$m.json" "$T/$m.mp4" >/dev/null
  enc "$T/$m.mp4" "$M/moves/$m.mp4" 576:720 24
  poster "$T/$m.mp4" "$M/moves/$m.jpg" 1.25 576:720
done

# stills: relight grid, aperture stops, sets
still() { $F render "$1" "$T/s.png" >/dev/null && ffmpeg -v error -y -i "$T/s.png" -q:v 3 "$2"; }
for i in 0 1 2 3 4 5 6 7 8; do still "site/scenes/relight_$i.json" "$M/relight/$i.jpg"; done
for i in 0 1 2 3 4; do still "site/scenes/aperture_$i.json" "$M/aperture/$i.jpg"; done
for s in plinth cyc arch orbs; do still "site/scenes/set_$s.json" "$M/set_$s.jpg"; done

# a frame-perfect recording of Fresnel's own controls, for the capture section
enc "$C/fresnel-moves.mp4" "$M/capture60.mp4" 480:-2 26
poster "$M/capture60.mp4" "$M/capture60-poster.jpg" 2.5 480:-2
rm -rf "$T"
echo done
