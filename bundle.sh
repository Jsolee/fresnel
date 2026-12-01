#!/bin/sh
# Build Plató.app into target/ (pass --install to copy it to /Applications).
set -e
cd "$(dirname "$0")"
cargo build --release
APP=target/Plató.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/plato "$APP/Contents/MacOS/plato"
if [ ! -f brand/icon/AppIcon.icns ]; then
  SET=target/AppIcon.iconset; mkdir -p $SET
  ./brand/render.sh brand/icon/icon.svg target/icon-1024.png 1024 1024
  for s in 16 32 128 256 512; do
    sips -z $s $s target/icon-1024.png --out $SET/icon_${s}x${s}.png >/dev/null
    sips -z $((s*2)) $((s*2)) target/icon-1024.png --out $SET/icon_${s}x${s}@2x.png >/dev/null
  done
  iconutil -c icns $SET -o brand/icon/AppIcon.icns
fi
cp brand/icon/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Plató</string>
  <key>CFBundleDisplayName</key><string>Plató</string>
  <key>CFBundleIdentifier</key><string>cat.plato.app</string>
  <key>CFBundleExecutable</key><string>plato</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$APP" >/dev/null 2>&1 || true
if [ "$1" = "--install" ]; then rm -rf /Applications/Plató.app && cp -R "$APP" /Applications/ && echo "Installed /Applications/Plató.app"; fi
echo "$APP"
