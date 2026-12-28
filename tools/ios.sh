#!/bin/zsh
# Builds dist/ios/<sim or device>/Diastole.app for the simulator, or with `device` for an iPhone, and starts it there.
# Whatever follows goes to the game: ./tools/ios.sh sim --demo --level 4
# Needs Xcode, and once: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
# An iPhone also needs developer mode, and Xcode an account. The app and the phone are then registered with Apple under that account.
# PHONE names one of several iPhones, TEAM another team than that of the certificate. BUILD=only stops before anything on the phone changes,
# for tools/phone.py, which waits for its turn there.
set -e
cd "$(dirname "$0")/.."
where=${1:-sim}
[[ $where == sim || $where == device ]] || { sed -n '2,7s/^# //p' "$0"; exit 2 }
(( $# )) && shift
id=io.github.hendrikreh.diastole
least=17.0

# The selected developer folder may be the small one without iPhones.
if ! xcrun --sdk iphoneos --show-sdk-path >/dev/null 2>&1; then
  for x in /Applications/Xcode.app(N) ~/Applications/Xcode.app(N) /Volumes/*/Applications/Xcode.app(N); do
    export DEVELOPER_DIR=$x/Contents/Developer
    break
  done
fi
if [[ $where == sim ]]; then
  sdk=iphonesimulator target=aarch64-apple-ios-sim platform=iPhoneSimulator kind=iossim
else
  sdk=iphoneos target=aarch64-apple-ios platform=iPhoneOS kind=ios
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

# Only the Rust of rustup has the parts for iPhones, whatever other one is in the PATH.
RUSTC=$(rustup which rustc) IPHONEOS_DEPLOYMENT_TARGET=$least "$(rustup which cargo)" build --release --target $target

# Files that are gone from assets stay in here until somebody clears the folder.
app=dist/ios/$where/Diastole.app
mkdir -p "$app/assets"
# iOS 27 ends every program built with its own SDK that does not start by scenes, and winit 0.30 does not. One that says it
# was built with the SDK before may still start the old way. The App Store will want the real thing.
xcrun vtool -set-build-version $kind $least 26.0 -replace -output "$app/Diastole" target/$target/release/diastole
rsync -a --exclude .DS_Store assets/audio assets/models assets/pictures assets/textures "$app/assets/"
cp -f LICENSE.md "$app/"
python3 tools/licences.py "$app/Third-party licences.txt"
# iOS cuts the corners itself and wants nothing transparent.
for s in 120 180 152 167; do
  magick tools/icon.png -background "#0b1410" -alpha remove -alpha off -resize ${s}x$s "$app/Icon-$s.png"
done

cat > "$app/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Diastole</string>
  <key>CFBundleDisplayName</key><string>Diastole</string>
  <key>CFBundleIdentifier</key><string>$id</string>
  <key>CFBundleExecutable</key><string>Diastole</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
  <key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>Icon-120</string><string>Icon-180</string></array></dict></dict>
  <key>CFBundleIcons~ipad</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>Icon-152</string><string>Icon-167</string></array></dict></dict>
  <key>DTPlatformName</key><string>$sdk</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>$least</string>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string><string>metal</string></array>
  <key>UIRequiresFullScreen</key><true/>
  <key>UIStatusBarHidden</key><true/>
  <key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>
</dict></plist>
P
plutil -lint -s "$app/Info.plist"

if [[ $where == sim ]]; then
  codesign --force --sign - "$app"
  xcrun simctl list devices booted | grep -q Booted || { echo "Built $app. Start a simulator to run it."; exit 0 }
  xcrun simctl install booted "$app"
  xcrun simctl launch --terminate-running-process booted $id "$@"
else
  # The iPhone that is plugged in or paired, or the one that PHONE names.
  xcrun devicectl list devices --json-output dist/ios/devices.json >/dev/null
  found=$(PHONE=$PHONE python3 - dist/ios/devices.json <<'P'
import json, os, sys
phones = [(d["hardwareProperties"]["udid"], d["deviceProperties"].get("name", "")) for d in json.load(open(sys.argv[1]))["result"]["devices"]
          if d["hardwareProperties"].get("platform") == "iOS" and d["hardwareProperties"].get("reality") != "simulated"
          and d["connectionProperties"].get("tunnelState") != "unavailable"]
want = os.environ.get("PHONE")
print(*[u for u, name in phones if not want or want in (u, name)][:1])
P
)
  [[ -n $found ]] || { echo "Built $app, but no iPhone is connected."; exit 1 }

  # Apple wants to know the app and the phone. Xcode tells it, but only for a project, so an empty one asks.
  team=${TEAM:-$(security find-certificate -c "Apple Development" -p | openssl x509 -noout -subject | sed -nE 's/.*OU ?= ?([A-Z0-9]{10}).*/\1/p')}
  asks=dist/ios/signing
  mkdir -p $asks/Signing.xcodeproj
  echo 'int main(void) { return 0; }' > $asks/main.c
  cat > $asks/Signing.xcodeproj/project.pbxproj <<P
// !\$*UTF8*\$!
{ archiveVersion = 1; classes = {}; objectVersion = 56; rootObject = A0; objects = {
  A0 = { isa = PBXProject; buildConfigurationList = C0; compatibilityVersion = "Xcode 14.0"; mainGroup = G0; targets = (T0); };
  G0 = { isa = PBXGroup; children = (F0, F1); sourceTree = "<group>"; };
  F0 = { isa = PBXFileReference; lastKnownFileType = sourcecode.c.c; path = main.c; sourceTree = "<group>"; };
  F1 = { isa = PBXFileReference; explicitFileType = wrapper.application; path = Signing.app; sourceTree = BUILT_PRODUCTS_DIR; };
  B0 = { isa = PBXBuildFile; fileRef = F0; };
  S0 = { isa = PBXSourcesBuildPhase; buildActionMask = 2147483647; files = (B0); runOnlyForDeploymentPostprocessing = 0; };
  T0 = { isa = PBXNativeTarget; name = Signing; productName = Signing; productType = "com.apple.product-type.application"; productReference = F1; buildPhases = (S0); buildRules = (); dependencies = (); buildConfigurationList = C1; };
  C0 = { isa = XCConfigurationList; buildConfigurations = (D0); defaultConfigurationName = Release; };
  C1 = { isa = XCConfigurationList; buildConfigurations = (D1); defaultConfigurationName = Release; };
  D0 = { isa = XCBuildConfiguration; name = Release; buildSettings = { SDKROOT = iphoneos; IPHONEOS_DEPLOYMENT_TARGET = $least; }; };
  D1 = { isa = XCBuildConfiguration; name = Release; buildSettings = { PRODUCT_NAME = Signing; PRODUCT_BUNDLE_IDENTIFIER = $id; GENERATE_INFOPLIST_FILE = YES; CODE_SIGN_STYLE = Automatic; DEVELOPMENT_TEAM = $team; TARGETED_DEVICE_FAMILY = "1,2"; }; };
}; }
P
  xcodebuild -quiet -project $asks/Signing.xcodeproj -scheme Signing -configuration Release -destination "id=$found" -derivedDataPath $asks/build \
    -allowProvisioningUpdates -allowProvisioningDeviceRegistration build
  # The profile may be one for all apps, with a star for the name. The rights in the signed empty app name this one.
  signed=$asks/build/Build/Products/Release-iphoneos/Signing.app
  cp -f $signed/embedded.mobileprovision "$app/"
  codesign -d --entitlements - --xml $signed 2>/dev/null | plutil -convert xml1 -o dist/ios/entitlements.plist -
  codesign --force --sign "Apple Development" --entitlements dist/ios/entitlements.plist "$app"
  [[ $BUILD == only ]] && { echo "Built $app."; exit 0 }
  xcrun devicectl device install app --device $found "$app"
  xcrun devicectl device process launch --terminate-existing --device $found $id -- "$@"
fi
