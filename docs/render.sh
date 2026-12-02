#!/bin/sh
# Regenerate the README's images from docs/*.json and the landing's media (run site/render.sh first).
# docs/editor.jpg is a window capture: FRESNEL_SNAPSHOT=out.png FRESNEL_SNAPSHOT_CHECK=1 FRESNEL_SNAPSHOT_T=14.4 fresnel docs/editor.json
set -e
cd "$(dirname "$0")/.."
F=./target/release/fresnel
M=site/public/media
D=docs
T=$(mktemp -d)
loop() { ffmpeg -v error -y -i "$1" -vf "fps=24,scale=$3:-2:flags=lanczos" -an -loop 0 -c:v libwebp_anim -quality 78 -compression_level 6 "$2"; }

for s in banner lens keyboard; do $F render "$D/$s.json" "$T/$s.png" --time 1 >/dev/null; done
ffmpeg -v error -y -i "$T/banner.png" -q:v 3 "$D/banner.jpg"
ffmpeg -v error -y -i "$T/lens.png" -i "$T/keyboard.png" -filter_complex "hstack=inputs=2" -q:v 3 "$D/detail.jpg"
ffmpeg -v error -y -i "$M/set_plinth.jpg" -i "$M/set_cyc.jpg" -i "$M/set_arch.jpg" -i "$M/set_orbs.jpg" -filter_complex "hstack=inputs=4,scale=2400:-2" -q:v 3 "$D/sets.jpg"
$F storyboard site/scenes/keynote_fresnel.json "$T/board.png" >/dev/null
ffmpeg -v error -y -i "$T/board.png" -q:v 3 "$D/storyboard.jpg"

loop "$M/film.mp4" "$D/film.webp" 360
mkdir -p "$D/moves"
for m in reveal orbit push dolly-zoom spiral whip; do loop "$M/moves/$m.mp4" "$D/moves/$m.webp" 288; done
rm -rf "$T"
echo done
