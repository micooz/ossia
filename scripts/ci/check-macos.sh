#!/bin/bash
# Keep the same checks on hosted macOS and the dedicated mini.
set -euo pipefail
tests=(--workspace --exclude ossia-score --exclude ossia-types --exclude ossia-api --lib --bins --tests)
watcher=watcher_debounces_atomic_saves_and_recovers_deleted_file

case "${1:-all}" in
  all)
    pnpm install --frozen-lockfile
    for phase in disk ui lint rust sounds watcher keyboard; do
      echo "::group::$phase"
      bash "$0" "$phase"
      echo "::endgroup::"
    done
    ;;
  disk) pnpm exec vp test tests/scripts/platform/macos ;;
  ui) pnpm build:ui ;;
  lint) cargo clippy --workspace --all-targets -- -D warnings ;;
  rust) cargo test "${tests[@]}" -- --test-threads=1 --skip "$watcher" ;;
  sounds)
    node scripts/audio/packs.mjs "${OSSIA_TEST_SOUND_PACKS:?}"
    cargo test -p ossia-desktop --lib sounds::tests::verify_sound_archives -- --ignored
    ;;
  watcher) cargo test "${tests[@]}" -- --test-threads=1 "$watcher" ;;
  keyboard) pnpm --filter @ossia/ui exec playwright test --project=browser tests/score/annotation-platform.browser.spec.ts ;;
  *) echo "Unknown macOS check" >&2; exit 2 ;;
esac
