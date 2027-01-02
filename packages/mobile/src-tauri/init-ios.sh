#!/usr/bin/env bash
# Run from packages/mobile with the pinned Tauri CLI on PATH.
set -eu
tauri ios init --ci --skip-targets-install
cd src-tauri/gen/apple
# Tauri initializes the project with its own icon set. Reuse the repository's
# iOS exports, keeping the generated asset catalog's filenames and metadata.
cp ../../../../desktop/src-tauri/icons/ios/*.png Assets.xcassets/AppIcon.appiconset/
cp ../../../../desktop/src-tauri/icons/ios/AppIcon-60x60@2x.png ossia-mobile_iOS/OssiaMark.png
wordmark=Assets.xcassets/OssiaWordmark.imageset
mkdir -p "$wordmark"
cp ../../../../desktop/src/main/assets/ossia-logo.svg "$wordmark/Ossia.svg"
cat > "$wordmark/Contents.json" <<'JSON'
{
  "images": [{ "idiom": "universal", "filename": "Ossia.svg" }],
  "info": { "author": "xcode", "version": 1 },
  "properties": { "preserves-vector-representation": true, "template-rendering-intent": "template" }
}
JSON
cp -R ../../locales/*.lproj ossia-mobile_iOS/
node ../../ios-notices.mjs
xcodegen generate
