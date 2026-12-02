#!/bin/sh
# Builds icon/AppIcon.icns: the rendered lit-edge phone for large sizes, the flat symbol for 16 and 32 px.
set -e
cd "$(dirname "$0")/.."
T=../target/icon; mkdir -p $T/AppIcon.iconset
../target/release/fresnel render icon/icon-scene.json $T/raw.png --time 0 >/dev/null 2>&1
ffmpeg -v error -y -i $T/raw.png -vf "format=rgba,geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='255*clip(186.5-hypot(max(abs(X-411.5)-(412-186),0),max(abs(Y-411.5)-(412-186),0)),0,1)',pad=1024:1024:100:100:color=0x00000000" icon/icon-1024.png
printf '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect x="2" y="2" width="96" height="96" rx="22" fill="#0b0a08"/><g transform="translate(29,16) scale(0.68)">%s</g></svg>' "$(sed -e 's/<svg[^>]*>//' -e 's#</svg>##' logo/symbol-small.svg)" > $T/small.svg
for s in 16 32 64; do ./render.sh $T/small.svg $T/small-$s.png $s $s; done
S=$T/AppIcon.iconset
cp $T/small-16.png $S/icon_16x16.png; cp $T/small-32.png $S/icon_16x16@2x.png; cp $T/small-32.png $S/icon_32x32.png; cp $T/small-64.png $S/icon_32x32@2x.png
for s in 128 256 512; do sips -z $s $s icon/icon-1024.png --out $S/icon_${s}x${s}.png >/dev/null; sips -z $((s*2)) $((s*2)) icon/icon-1024.png --out $S/icon_${s}x${s}@2x.png >/dev/null; done
iconutil -c icns $S -o icon/AppIcon.icns
echo icon/AppIcon.icns
