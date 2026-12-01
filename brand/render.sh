#!/bin/sh
# Rasterize a brand SVG with headless Chrome: ./render.sh in.svg out.png width height [background]
set -e
SVG="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
HTML="$(mktemp -t plato).html"
printf '<html><body style="margin:0;background:%s"><img src="file://%s" style="width:%spx;height:%spx;display:block"></body></html>' "${5:-transparent}" "$SVG" "$3" "$4" > "$HTML"
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --hide-scrollbars --disable-gpu \
  --default-background-color=00000000 --force-device-scale-factor=1 --window-size="$3,$4" \
  --screenshot="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")" "file://$HTML" >/dev/null 2>&1
rm -f "$HTML"
