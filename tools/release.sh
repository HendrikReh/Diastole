#!/bin/zsh
# Builds dist/Diastole-<version>-macOS-arm64.zip for others to download: signed with a Developer ID, notarized by Apple
# and checked the way it arrives. Sends the app to Apple.
# Needs the certificate and, once: xcrun notarytool store-credentials <profile>. Choose another profile with NOTARY_PROFILE.
set -e
cd "$(dirname "$0")/.."
profile=${NOTARY_PROFILE:-HendrikReh-Notary}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/Diastole.app
zip=dist/Diastole-$version-macOS-arm64.zip
grep -q "^## \[$version\]" CHANGELOG.md || { echo "CHANGELOG.md has no section for $version"; exit 1 }
cargo test --quiet
SIGN_AS="Developer ID Application" ./tools/package.sh

work=$(mktemp -d)
ditto -c -k --keepParent "$app" $work/upload.zip
xcrun notarytool submit $work/upload.zip --keychain-profile "$profile" --wait --timeout 30m --output-format json | tee $work/answer.json
grep -q '"status" *: *"Accepted"' $work/answer.json || { echo "Apple did not accept it. See: xcrun notarytool log <id> --keychain-profile $profile"; exit 1 }
xcrun stapler staple "$app"
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"

ditto -x -k "$zip" $work/arrived
codesign --verify --deep --strict $work/arrived/Diastole.app
xcrun stapler validate $work/arrived/Diastole.app
spctl --assess --type execute --verbose $work/arrived/Diastole.app
rm -rf $work
echo "Built $zip ($(du -h "$zip" | cut -f1 | tr -d ' '))"
shasum -a 256 "$zip"
