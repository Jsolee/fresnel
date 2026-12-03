#!/bin/sh
# Regenerate the README's images and loops from docs/*.json, the site scenes and the templates.
# docs/editor.jpg is a window capture: FRESNEL_SNAPSHOT=out.png FRESNEL_SNAPSHOT_CHECK=1 FRESNEL_SNAPSHOT_T=14.4 fresnel docs/editor.json
set -e
cd "$(dirname "$0")/.."
F=./target/release/fresnel
M=site/public/media
D=docs
T=$(mktemp -d)
# loops at twice their size in the README (Retina), 30 fps, from Fresnel's own masters (H.264 CRF 18)
loop() { ffmpeg -v error -y -i "$1" -vf "fps=30,scale=$3:-2:flags=lanczos" -an -loop 0 -c:v libwebp_anim -quality 92 -compression_level 4 "$2"; }

for s in banner lens keyboard; do $F render "$D/$s.json" "$T/$s.png" --time 1 >/dev/null; done
ffmpeg -v error -y -i "$T/banner.png" -q:v 3 "$D/banner.jpg"
ffmpeg -v error -y -i "$T/lens.png" -i "$T/keyboard.png" -filter_complex "hstack=inputs=2" -q:v 3 "$D/detail.jpg"
ffmpeg -v error -y -i "$M/set_plinth.jpg" -i "$M/set_cyc.jpg" -i "$M/set_arch.jpg" -i "$M/set_orbs.jpg" -filter_complex "hstack=inputs=4,scale=2400:-2" -q:v 3 "$D/sets.jpg"
$F storyboard site/scenes/keynote_fresnel.json "$T/board.png" >/dev/null
ffmpeg -v error -y -i "$T/board.png" -q:v 3 "$D/storyboard.jpg"

$F render site/scenes/keynote_fresnel.json "$T/film.mp4" >/dev/null
loop "$T/film.mp4" "$D/film.webp" 540
mkdir -p "$D/moves"
for m in reveal orbit push dolly-zoom spiral whip; do
  $F render "site/scenes/web/move_$m.json" "$T/$m.mp4" >/dev/null
  loop "$T/$m.mp4" "$D/moves/$m.webp" 552
done
# the templates as Fresnel's own captures fill them
mkdir -p "$D/templates"
for f in templates/*.json; do
  n=$(basename "$f" .json)
  sed -e 's/"CAPTURE_PHONE"/"fresnel-hero.png"/; s/"CAPTURE_A"/"fresnel-moves.png"/; s/"CAPTURE_B"/"fresnel-light.png"/' \
      -e 's/"CAPTURE_DESKTOP"/"fresnel-site-desktop.png"/; s/"RECORDING_[A-Z]*_MP4"/"fresnel-moves.mp4"/' \
      -e 's|"LOGO_PNG"|"site/scenes/assets/wordmark-2400.png"|; s/"Your App"/"Fresnel"/; s/"fps": 60/"fps": 30/' \
      -e 's/"size": "story"/"size": "720x1280"/; s/"size": "post"/"size": "720x900"/; s/"size": "landscape"/"size": "1280x720"/' "$f" > "$T/$n.json"
  $F render "$T/$n.json" "$T/$n.mp4" >/dev/null
  if [ "$n" = laptop_open ]; then w=820; else w=400; fi
  loop "$T/$n.mp4" "$D/templates/$n.webp" $w
done
rm -rf "$T"
echo done
