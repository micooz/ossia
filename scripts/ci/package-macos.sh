#!/bin/bash
# Run in a clean, verified main checkout on the dedicated macOS account.
set -euo pipefail
test "$(git rev-parse HEAD)" = "${SHA:?}"
# Keep host proc macros loadable with the mini's linker. Target binaries
# retain the release profile used by the hosted macOS builds.
export CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none
pnpm install --frozen-lockfile
pnpm --dir .github/actions/mini-artifact install --frozen-lockfile --ignore-scripts
pnpm generate:docs
# The service account cannot automate Finder. Install the layout writer
# outside the source tree and keep Python dependencies local to this job.
/usr/bin/python3 -m venv "$RUNNER_TEMP/layout"
export OSSIA_DMG_PYTHON="$RUNNER_TEMP/layout/bin/python"
"$OSSIA_DMG_PYTHON" -m pip install --disable-pip-version-check --only-binary=:all: \
  --require-hashes -r scripts/ci/dmg-requirements.txt
mkdir -p artifacts/candidates

# Only promote a complete pair after package has run every installed-payload test.
for arch in arm64 x86_64; do
  echo "::group::Package $arch"
  if (
    if [[ "$arch" == x86_64 ]]; then
      /usr/bin/arch -x86_64 /usr/bin/true || exit 1
      rustup target add x86_64-apple-darwin || exit 1
    fi
    node scripts/engine/engine.mjs install --target="darwin-$arch" --download &&
      pnpm package --target="darwin-$arch" --release-tag="${TAG:?}" &&
      cd "artifacts/macos-$arch" &&
      shasum -a 256 -c SHA256SUMS &&
      mkdir "../candidates/$arch" &&
      cp ./*.dmg ./*.app.zip SHA256SUMS "../candidates/$arch/"
  ); then
    echo "Verified $arch"
  else
    echo "::warning::No verified $arch package; use the hosted runner"
  fi
  echo "::endgroup::"
done
