#!/bin/zsh
# --check stops after the local checks. With no arguments this signs the Mac app and sends it to Apple.
# Needs the certificate and, once: xcrun notarytool store-credentials <profile>. Choose another profile with NOTARY_PROFILE.
set -e
set -o pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 1 || ( $# -eq 1 && $1 != --check ) ]]; then
  echo "Usage: ./tools/release.sh [--check]" >&2
  exit 2
fi
version=$(python3 tools/preflight.py)
if [[ $1 == --check ]]; then
  echo "Local checks passed for $version. Nothing was built or sent."
  exit 0
fi

profile=${NOTARY_PROFILE:-HendrikReh-Notary}
app=dist/Diastole.app
zip=dist/Diastole-$version-macOS-arm64.zip
cargo test --locked --quiet
SIGN_AS="Developer ID Application" ./tools/package.sh
[[ $(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist") == "$version" ]] || { echo "Unexpected app version" >&2; exit 1 }

# Build and verify the download on the same volume before claiming its final name.
work=$(mktemp -d dist/.release.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
ditto -c -k --keepParent "$app" "$work/upload.zip"
xcrun notarytool submit "$work/upload.zip" --keychain-profile "$profile" --wait --timeout 30m --output-format json | tee "$work/answer.json"
[[ $(plutil -extract status raw "$work/answer.json") == Accepted ]] || { echo "Apple did not accept it. See: xcrun notarytool log <id> --keychain-profile $profile"; exit 1 }
xcrun stapler staple "$app"
ditto -c -k --keepParent "$app" "$work/download.zip"
ditto -x -k "$work/download.zip" "$work/arrived"
codesign --verify --deep --strict "$work/arrived/Diastole.app"
xcrun stapler validate "$work/arrived/Diastole.app"
spctl --assess --type execute --verbose "$work/arrived/Diastole.app"
ln "$work/download.zip" "$zip"
echo "Built $zip ($(du -h "$zip" | cut -f1 | tr -d ' '))"
shasum -a 256 "$zip"
