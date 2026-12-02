#!/bin/sh
# Build Fresnel.app into target/ (pass --install to copy it to /Applications).
set -e
cd "$(dirname "$0")"
cargo build --release
APP=target/Fresnel.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/fresnel "$APP/Contents/MacOS/fresnel"
[ -f brand/icon/AppIcon.icns ] || ./brand/icon/build.sh
cp brand/icon/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Fresnel</string>
  <key>CFBundleDisplayName</key><string>Fresnel</string>
  <key>CFBundleIdentifier</key><string>cat.jsolee.fresnel</string>
  <key>CFBundleExecutable</key><string>fresnel</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$APP" >/dev/null 2>&1 || true
if [ "$1" = "--install" ]; then rm -rf /Applications/Fresnel.app && cp -R "$APP" /Applications/ && echo "Installed /Applications/Fresnel.app"; fi
echo "$APP"
