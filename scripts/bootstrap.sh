#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
revision=4e136d8ef31b7c4748fbfac606ca463f3efd7537
if [[ ! -d vendor/servo/.git ]]; then
  git clone --depth 1 --branch v0.8.0 https://github.com/servo/servo.git vendor/servo
fi
actual=$(git -C vendor/servo rev-parse HEAD)
if [[ "$actual" != "$revision" ]]; then
  printf 'Servo revision mismatch: %s\n' "$actual" >&2
  exit 1
fi
# Upgrade an existing parser before checking the full tree. Older patches
# overlap, so replaying them individually on a prepared checkout can fail.
adaptive_patch="$PWD/patches/servo-adaptive-modules.patch"
if git -C vendor/servo apply --check "$adaptive_patch" 2>/dev/null; then
  git -C vendor/servo apply "$adaptive_patch"
fi
if ! python3 scripts/check-servo-patches.py; then
for patch_name in servo-transient-observers servo-sync-host servo-time-origin servo-keyboard-click servo-binary-host servo-small-dom-scheduling servo-safe-cut servo-document-envelope servo-font-lifecycle servo-ime-composition servo-native-editing servo-message-port-lifetime servo-range-geometry servo-app-origin servo-indexeddb-durable-delete servo-overflow-wrap servo-ime-event-order servo-worker-terminate-wakeup servo-worker-resource-release servo-offset-queries servo-worker-terminated-errors servo-precise-scroll servo-canvas-image-offset servo-canvas-join-controls servo-bridge-document servo-parallel-modules servo-adaptive-modules servo-editor-shaders; do
  # The adaptive scheduler changes the file created by parallel-modules.
  if [[ "$patch_name" == servo-parallel-modules ]] && git -C vendor/servo apply --reverse --check "$adaptive_patch" 2>/dev/null; then
    continue
  fi
  # The envelope extension supersedes contexts in both host-call patches.
  if [[ "$patch_name" == servo-sync-host || "$patch_name" == servo-binary-host ]] && git -C vendor/servo apply --reverse --check "$PWD/patches/servo-document-envelope.patch" 2>/dev/null; then
    continue
  fi
  patch_path="$PWD/patches/$patch_name.patch"
  # The binary extension modifies the same generated binding/trait contexts.
  # Its successful reverse check establishes that the preceding sync patch is
  # already present; testing that older patch in isolation would be ambiguous.
  if [[ "$patch_name" == servo-sync-host ]] && git -C vendor/servo apply --reverse --check "$PWD/patches/servo-binary-host.patch" 2>/dev/null; then
    continue
  fi
  if ! git -C vendor/servo apply --reverse --check "$patch_path" 2>/dev/null; then
    git -C vendor/servo apply --check "$patch_path"
    git -C vendor/servo apply "$patch_path"
  fi
done
  python3 scripts/check-servo-patches.py
fi
python3 scripts/prepare-stylo.py
python3 scripts/prepare-webrender.py
python3 scripts/prepare-winit.py
pnpm --dir app install --frozen-lockfile
pnpm --dir app run build
if [[ "${1:-}" == "--prepare-only" ]]; then
  exit 0
fi
if [[ "${1:-}" == "--aot" ]]; then
  bash scripts/build-aot.sh
  node scripts/prepare-wpt.mjs
  cargo build --locked --features aot
else
  cargo build --locked
fi
