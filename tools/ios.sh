#!/bin/zsh
# Builds dist/ios/<sim or device>/Diastole.app for the simulator, or with `device` for an iPhone, and starts it there.
# Whatever follows goes to the game: ./tools/ios.sh sim --demo --level 4
# With `store` it packs dist/ios/store/Diastole.xcarchive, from which Xcode makes what the App Store takes. That stays on this Mac and asks
# nobody. SIGN=store goes on to dist/ios/store/Diastole.ipa: Xcode then registers the app with Apple and has a certificate and a profile
# for the App Store made under your account. It never uploads.
# Needs Xcode, and once: rustup target add aarch64-apple-ios aarch64-apple-ios-sim
# An iPhone also needs developer mode, and Xcode an account. The app and the phone are then registered with Apple under that account.
# PHONE names one of several iPhones or simulators, TEAM another team than that of the certificate. BUILD=only stops before installing or launching
# on a simulator or phone. The device build can still register the phone with Apple.
set -e
cd "$(dirname "$0")/.."
where=${1:-sim}
[[ $where == sim || $where == device || $where == store ]] || { sed -n '2,/^set -e/s/^# //p' "$0"; exit 2 }
(( $# )) && shift
if [[ $where == store && $SIGN == store && ( -e dist/ios/store/Diastole.ipa || -L dist/ios/store/Diastole.ipa ) ]]; then
  echo "Move the existing dist/ios/store/Diastole.ipa before exporting another one." >&2
  exit 1
fi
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
  sdk=iphonesimulator target=aarch64-apple-ios-sim platform=iPhoneSimulator
else
  sdk=iphoneos target=aarch64-apple-ios platform=iPhoneOS
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The App Store wants a higher number with every upload of a version, and commits only ever get more.
number=$version
[[ $where == store ]] && number=$(git rev-list --count HEAD)

# Only the Rust of rustup has the parts for iPhones, whatever other one is in the PATH.
source tools/bundle.sh
trap cleanup_bundle EXIT ZERR
export PATH="$(dirname "$(rustup which cargo)"):$PATH"
export RUSTC="$(rustup which rustc)" IPHONEOS_DEPLOYMENT_TARGET=$least
# Calling Cargo directly skips rustup's library search path. rust-objcopy needs this copy of LLVM to strip debug info.
DYLD_FALLBACK_LIBRARY_PATH="${RUSTC:h:h}/lib${DYLD_FALLBACK_LIBRARY_PATH:+:$DYLD_FALLBACK_LIBRARY_PATH}" stage_app "dist/ios/$where" "$target"
cp -f tools/ios/PrivacyInfo.xcprivacy "$app/"

# The icon of the Mac without its frame. iOS cuts the corners itself and wants nothing transparent, so what the round corners of the
# Mac leave open gets the colour around it. The App Store takes the icon from the catalogue, in its full size.
icons=$work/icons
mkdir -p $icons/Assets.xcassets/AppIcon.appiconset
magick tools/icon.png -crop 824x824+100+100 +repage \( +clone -background "#0c1407" -alpha remove -blur 0x30 \) +swap -composite \
  -alpha off -resize 1024x1024 -strip $icons/Assets.xcassets/AppIcon.appiconset/AppIcon.png
echo '{"info":{"author":"xcode","version":1}}' > $icons/Assets.xcassets/Contents.json
echo '{"images":[{"filename":"AppIcon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"xcode","version":1}}' \
  > $icons/Assets.xcassets/AppIcon.appiconset/Contents.json
xcrun actool $icons/Assets.xcassets --compile "$app" --app-icon AppIcon --platform $sdk --minimum-deployment-target $least \
  --target-device iphone --target-device ipad --output-partial-info-plist $icons/icons.plist --warnings --errors > $icons/actool.log || { cat $icons/actool.log; exit 1 }

# What Xcode writes into every app about itself. The App Store looks there for the version of the SDK. The game encrypts nothing. Without the
# line that says so, Apple asks about it at every upload.
sdk_version=$(xcrun --sdk $sdk --show-sdk-version) sdk_build=$(xcrun --sdk $sdk --show-sdk-build-version)
xcode=($(xcodebuild -version | sed -nE 's/^(Xcode|Build version) //p'))
xcode_number=$(printf '%d%d%d' ${${(s:.:)${:-$xcode[1].0.0}}[1,3]})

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
  <key>CFBundleVersion</key><string>$number</string>
  <key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
  <key>BuildMachineOSBuild</key><string>$(sw_vers -buildVersion)</string>
  <key>DTPlatformName</key><string>$sdk</string>
  <key>DTPlatformVersion</key><string>$sdk_version</string>
  <key>DTPlatformBuild</key><string>$sdk_build</string>
  <key>DTSDKName</key><string>$sdk$sdk_version</string>
  <key>DTSDKBuild</key><string>$sdk_build</string>
  <key>DTXcode</key><string>$xcode_number</string>
  <key>DTXcodeBuild</key><string>$xcode[2]</string>
  <key>ITSAppUsesNonExemptEncryption</key><false/>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>$least</string>
  <key>UIApplicationSceneManifest</key><dict>
    <key>UIApplicationSupportsMultipleScenes</key><false/>
    <key>UISceneConfigurations</key><dict><key>UIWindowSceneSessionRoleApplication</key><array><dict>
      <key>UISceneConfigurationName</key><string>Game</string>
    </dict></array></dict>
  </dict>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string><string>metal</string></array>
  <key>UIRequiresFullScreen</key><true/>
  <key>UIStatusBarHidden</key><true/>
  <key>UISupportedInterfaceOrientations</key><array><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string></array>
</dict></plist>
P
/usr/libexec/PlistBuddy -c "Merge $icons/icons.plist" "$app/Info.plist"
plutil -lint -s "$app/Info.plist" "$app/PrivacyInfo.xcprivacy"

# The team of the certificate for development.
team() {
  echo ${TEAM:-$(security find-certificate -c "Apple Development" -p | openssl x509 -noout -subject | sed -nE 's/.*OU ?= ?([A-Z0-9]{10}).*/\1/p')}
}

if [[ $where == sim ]]; then
  codesign --force --sign - "$app"
  install_bundle "$app"
  app=$output/Diastole.app
  [[ $BUILD == only ]] && { echo "Built $app."; exit 0 }
  # An Apple TV may be on, too, so "booted" is not enough.
  on=$(xcrun simctl list devices booted | sed -nE '/-- iOS/,/-- (tv|watch|vision)OS/s/^ *(.*) \(([0-9A-F-]{36})\) \(Booted\).*/\2 \1/p' | grep -F -m1 "$PHONE" | cut -d' ' -f1 || true)
  [[ -n $on ]] || { echo "Built $app. Start a simulator to run it."; exit 0 }
  xcrun simctl install $on "$app"
  xcrun simctl launch --terminate-running-process $on $id "$@"
elif [[ $where == store ]]; then
  # Signed for development, as Xcode does with its archives. The profile is one that an earlier `device` left on this Mac.
  team=$(team)
  python3 - $team $id "$app/embedded.mobileprovision" dist/ios/store/entitlements.plist <<'P'
import datetime, pathlib, plistlib, shutil, subprocess, sys
team, app, profile, rights = sys.argv[1:]
found = []
for f in (pathlib.Path.home() / "Library/Developer/Xcode/UserData/Provisioning Profiles").glob("*.mobileprovision"):
    p = plistlib.loads(subprocess.run(["security", "cms", "-D", "-i", f], capture_output=True, check=True).stdout)
    own, name = p["Entitlements"], p["Entitlements"].get("application-identifier", "").split(".", 1)[-1]
    if "iOS" in p["Platform"] and team in p["TeamIdentifier"] and own.get("get-task-allow") and p["ExpirationDate"] > datetime.datetime.now() and name in (app, "*"):
        found.append((name == app, p["ExpirationDate"], f, own))
if not found:
    sys.exit("No profile for development on this Mac. ./tools/ios.sh device makes one.")
_, _, f, own = max(found, key=lambda x: x[:2])
own = {k: v for k, v in own.items() if k in ("application-identifier", "com.apple.developer.team-identifier", "get-task-allow")}
own["application-identifier"] = own["application-identifier"].replace("*", app)
shutil.copyfile(f, profile)
pathlib.Path(rights).write_bytes(plistlib.dumps(own))
P
  xcrun strip -S -x "$app/Diastole"
  codesign --force --timestamp=none --sign "Apple Development" --entitlements dist/ios/store/entitlements.plist "$app"
  codesign --verify --strict "$app"

  archive=$work/Diastole.xcarchive
  mkdir -p $archive/Products/Applications
  ditto "$app" $archive/Products/Applications/Diastole.app
  cat > $archive/Info.plist <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>ArchiveVersion</key><integer>2</integer>
  <key>CreationDate</key><date>$(date -u +%Y-%m-%dT%H:%M:%SZ)</date>
  <key>Name</key><string>Diastole</string>
  <key>SchemeName</key><string>Diastole</string>
  <key>ApplicationProperties</key><dict>
    <key>ApplicationPath</key><string>Applications/Diastole.app</string>
    <key>Architectures</key><array><string>arm64</string></array>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$number</string>
    <key>SigningIdentity</key><string>Apple Development</string>
    <key>Team</key><string>$team</string>
  </dict>
</dict></plist>
P
  plutil -lint -s $archive/Info.plist
  install_bundle "$app"
  install_bundle "$archive"
  archive=$output/Diastole.xcarchive
  echo "Built $archive, version $version ($number). Nothing was sent to Apple."
  [[ $SIGN == store ]] || exit 0

  cat > dist/ios/store/export.plist <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>export</string>
  <key>signingStyle</key><string>automatic</string>
  <key>teamID</key><string>$team</string>
  <key>manageAppVersionAndBuildNumber</key><false/>
</dict></plist>
P
  xcodebuild -quiet -exportArchive -archivePath $archive -exportOptionsPlist dist/ios/store/export.plist -exportPath "$work/export" -allowProvisioningUpdates
  ln "$work/export/Diastole.ipa" "$output/Diastole.ipa"
  echo "Built dist/ios/store/Diastole.ipa, signed for the App Store. It was not uploaded."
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
  team=$(team)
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
  install_bundle "$app"
  app=$output/Diastole.app
  [[ $BUILD == only ]] && { echo "Built $app."; exit 0 }
  xcrun devicectl device install app --device $found "$app"
  xcrun devicectl device process launch --terminate-existing --device $found $id -- "$@"
fi
