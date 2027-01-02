#!/bin/bash
# Keep the same checks on hosted macOS and the dedicated mini.
set -euo pipefail
tests=(--workspace --exclude ossia-score --exclude ossia-types --lib --bins --tests)
watcher=watcher_debounces_atomic_saves_and_recovers_deleted_file

case "${1:-all}" in
  all)
    pnpm install --frozen-lockfile
    for phase in disk ui lint rust mobile sounds watcher keyboard ios; do
      echo "::group::$phase"
      bash "$0" "$phase"
      echo "::endgroup::"
    done
    ;;
  disk) pnpm exec vp test tests/scripts/platform/macos ;;
  ui) pnpm build:ui ;;
  lint) cargo clippy --workspace --all-targets -- -D warnings ;;
  rust) cargo test "${tests[@]}" -- --test-threads=1 --skip "$watcher" ;;
  mobile)
    cd packages/mobile/src-tauri
    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    ;;
  ios)
    cd packages/mobile
    pnpm ios:init
    pnpm tauri ios build --debug --target aarch64 --ci --no-sign --archive-only
    app=src-tauri/gen/apple/build/ossia-mobile_iOS.xcarchive/Products/Applications/Ossia.app
    test -x "$app/Ossia"
    test -s "$app/Notices.json"
    test ! -e "$app/embedded.mobileprovision"
    test ! -e "$app/_CodeSignature"
    cd src-tauri/native/ios
    xcodebuild -scheme tauri-plugin-ossia-native -destination 'platform=macOS,variant=Mac Catalyst' test -parallel-testing-enabled NO
    ;;
  sounds)
    node scripts/audio/packs.mjs "${OSSIA_TEST_SOUND_PACKS:?}"
    cargo test -p ossia-desktop --lib sounds::tests::verify_sound_archives -- --ignored
    ;;
  watcher) cargo test "${tests[@]}" -- --test-threads=1 "$watcher" ;;
  keyboard) pnpm --filter @ossia/desktop exec playwright test --project=browser tests/score/annotation-platform.browser.spec.ts ;;
  *) echo "Unknown macOS check" >&2; exit 2 ;;
esac
