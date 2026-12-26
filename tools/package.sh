#!/bin/zsh
# Builds dist/Diastole.app for Apple silicon and signs it for local use. tools/release.sh sets SIGN_AS to sign it for others.
set -e
cd "$(dirname "$0")/.."
# The same texts as in the game's About dialog.
about() { sed -n "s/^pub const $1: &str = \"\(.*\)\";/\1/p" src/about.rs }
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cargo build --release
app=dist/Diastole.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/assets"
cp -f target/release/diastole "$app/Contents/MacOS/Diastole"
# The levels are part of the program already.
cp -Rf assets/audio assets/models assets/pictures assets/textures "$app/Contents/Resources/assets/"
cp -f LICENSE.md "$app/Contents/Resources/"
python3 tools/licences.py "$app/Contents/Resources/Third-party licences.txt"
find "$app" -name .DS_Store -delete

set=$(mktemp -d)/Diastole.iconset
mkdir -p "$set"
for s in 16 32 128 256 512; do
  sips -z $s $s tools/icon.png --out "$set/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) tools/icon.png --out "$set/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/Diastole.icns"

cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Diastole</string>
  <key>CFBundleDisplayName</key><string>Diastole</string>
  <key>CFBundleIdentifier</key><string>io.github.hendrikreh.diastole</string>
  <key>CFBundleExecutable</key><string>Diastole</string>
  <key>CFBundleIconFile</key><string>Diastole</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHumanReadableCopyright</key><string>$(about COPYRIGHT)</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.arcade-games</string>
  <key>LSArchitecturePriority</key><array><string>arm64</string></array>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict></plist>
P
# macOS shows this file in "About Diastole", between the version and the copyright.
cat > "$app/Contents/Resources/Credits.html" <<P
<meta charset="utf-8">
<div style="font: 11px -apple-system; text-align: center">
<p>$(about TAGLINE)</p>
<p>$(about LICENCE)</p>
<p>$(about ENGINE)<br>$(about THANKS)</p>
<p><a href="https://hendrikreh.github.io/Diastole/">hendrikreh.github.io/Diastole</a></p>
</div>
P
if [[ -n $SIGN_AS ]]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_AS" "$app"
else
  codesign --force --sign - "$app"
fi
echo "Built $app ($(du -sh "$app" | cut -f1 | tr -d ' '))"
