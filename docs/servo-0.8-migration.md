# Servo 0.8 migration

Subsequent optimization and Worker termination results are recorded in
[offset-query optimization](offset-query-optimization.md). Measurements below
remain the migration baseline.

The runtime now pins Servo v0.8.0 at
`4e136d8ef31b7c4748fbfac606ca463f3efd7537`, released on 2026-11-09.
Primary upstream source: <https://github.com/servo/servo/releases/tag/v0.8.0>.
This is the Servo/SpiderMonkey JIT path. Static Hermes is not involved.

Resolved engine dependencies in `Cargo.lock`: Stylo 0.23.0, mozjs 0.26.13 and
mozjs_sys 153.6.0-1. The framework/SDK version remains 0.6.0-alpha.5; this source
increment does not publish or replace existing npm runtime packages.

## Integration changes

- Rebase the 19 ordered Weber patches onto the pinned upstream source. The
  clean-apply check compares every affected file with the prepared build tree.
- Enable Servo's renamed `subtlecrypto` feature instead of `webcrypto`.
- Prepare checksum-pinned Stylo 0.23.0 with the existing reusable TLS cache patch;
  its unit-tested helper remains identical to the prepared crate's helper.
- Read the Stylo version from its source pin when generating build fingerprints.
- Keep upstream `EditingAction` composition handling and `beforeinput` dispatch.
  Upstream composition end already finalizes without inserting the commit again,
  so Weber's old composition-active bit and DOM composition-event handlers are
  unnecessary. Keep the mutable-control checks and synchronous composition input
  before the next composition end callback. Ordinary input remains queued.
- Route contenteditable composition to Weber's live-DOM native editing path,
  while text controls use upstream editing actions. Adapt InputEvent flags and
  IME control calls to the actual 0.8 APIs.
- Port partial UTF-16 Range geometry to the new layout/reflow context API.
- Reuse 0.8's shaped-text slices for emergency wrapping. Preserve the new
  removable/hanging whitespace bookkeeping, including RTL glyph order; keep
  upstream intrinsic whitespace sizing outside emergency wrapping.
- Keep the Worker termination wakeup: upstream 0.8 still needs the control Exit
  message to wake an idle blocked worker. Keep upstream global teardown, cloning
  the notification channel before teardown and notifying the host only after
  the JS runtime is cleared. The destroyed DOM global is never read afterward.

The prior 0.7 executable, exact source, Stylo preparation, ordered patches,
lockfile and affected native-test evidence are retained under the ignored
`artifacts/servo-0.8-migration/` directory. The archived 0.7 source fingerprint
was independently recomputed as
`5f27f1d7646d6f0cde58176a37f206b7860f331fb1f5f4955a9b3e491f3dcdce`.

## Validation

On 2026-11-10 the release executable built with
`--release --locked --features layer-shell --target-dir target/optimized --offline`
matched the independently computed source fingerprint:
`d716221692c1740bb3c40099dfc9b8fcea3099bd368b0b8f24a621bb4943df92`.
The initial dependency fetch used network access; the final build was offline.

| Gate | Result |
| --- | --- |
| Ordered patches against pristine pinned Servo | 19/19; prepared source matches |
| Stylo archive + patch + tested helper | matches |
| Root Rust formatting | passed |
| Rust release unit tests | 29/29 |
| Selected browser primitives | 13/13 on HTTP and packaged paths |
| Partial/collapsed Range geometry | 13/13 on HTTP and packaged paths |
| Emergency wrapping/graphemes/intrinsic sizing | 13/13 on HTTP and packaged paths |
| Browser storage | 12 sequential launches, including restart/upgrade/delete/isolation |
| Native Fcitx5 Hangul text controls | 13/13 |
| Native contenteditable | 14/14, including Hangul and undo with live DOM identity |
| Actual Monaco 0.57.0 | 8/8 API cases on HTTP, live Vite, and packaged paths; native ASCII/Hangul, undo/redo, selection replacement, jamo deletion |
| Worker lifetime, reclamation enabled and disabled | both passed; 18 runtime releases per run, no surviving workers, busy-worker owner closure exits normally |

Every native result above records the same 0.8 build fingerprint. Each test uses
a newly created private GNOME headless Wayland compositor, private D-Bus and
disposable XDG profiles. Each compositor remained alive until test cleanup.
The host desktop and physical keyboard were not used. The locked compatibility
profiles and Monaco package source were not modified to obtain these passes.

An initial IME invocation selected an old prepared package; the fingerprint
gate rejected it. Both IME suites were rerun with the final 0.8 executable
explicitly selected. That old-package invocation is not 0.8 acceptance evidence.

For a fresh checkout, `scripts/bootstrap.sh` prepares the pinned engine and
dependencies. It deliberately rejects an existing vendor checkout at another
revision; preserve any old checkout and local edits before preparing the new
one. It does not reset an edited engine tree automatically.

Core checks:

```sh
python3 scripts/check-servo-patches.py
python3 scripts/prepare-stylo.py --check --offline
cargo fmt --check
cargo test --release --locked --features layer-shell --target-dir target/optimized --offline
cargo build --release --locked --features layer-shell --target-dir target/optimized --offline
```

Prepare the existing fixtures with `monaco-workflow.mjs`,
`large-app-workflow.mjs` (each named suite), `ime-workflow.mjs` and
`editing-workflow.mjs` before running the corresponding native scripts. Example:

```sh
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/monaco-native.mjs
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/ime-native.mjs \
  target/optimized/release/weber-servo
```

The IME and editing scripts accept the executable as a positional argument;
their default is a separately prepared package, which may predate this build.
Run native suites sequentially. Scored resource runs also require a source/build
fingerprint match and no concurrent build or native test.

## Performance comparison

Both versions ran the identical packaged Monaco resource fixture: a 500-line
editor, separately requested real TypeScript worker, 80 OS keypresses, 30 editor
replacements, and explicit editor/model disposal. Both used the normal glibc
allocator and enabled Worker/window memory reclamation. No forced GC, preload
allocator instrumentation, or intrusive engine memory reporting was enabled.

Four blocks ran in **0.7 / 0.8 / 0.8 / 0.7** order. Each block used one unscored
warmup and two scored fresh processes: four scored processes per version.
Both source fingerprints and executable hashes were checked; both scripts also
verified identical fixture manifests. No builds or other native suites ran
alongside the scored comparison.

Nearest-rank medians across the four per-process measurements:

| Metric | Servo 0.7 | Servo 0.8 |
| --- | ---: | ---: |
| Spawn to post-ready native presentation | 841.01 ms | 846.23 ms |
| Plaintext idle PSS | 257.61 MiB | 248.04 MiB |
| TypeScript-ready idle PSS | 462.63 MiB | 457.40 MiB |
| Native typing PSS | 522.74 MiB | 507.47 MiB |
| After 30 replacements, settled PSS | 613.68 MiB | 599.01 MiB |
| Explicitly disposed, settled PSS | 360.66 MiB | 357.79 MiB |
| Typing CPU, one logical core = 100% | 38.26% | 38.37% |

Startup ranges overlap: 836.21–863.55 ms versus 839.48–871.34 ms. Typing CPU
ranges overlap: 38.07–40.32% versus 37.83–40.59%. These samples show no clear
startup or input CPU improvement. Settled PSS medians are 2.87–15.27 MiB lower
across these checkpoints, but disposal ranges overlap (359.41–363.78 versus
344.21–365.26 MiB). This is a comparison of the complete pinned builds and
dependency graphs; it does not attribute changes to a specific upstream fix or
establish a universal memory saving, peak budget or leak-free endurance result.

The breakdown matters: file-backed PSS is about 10 MiB lower in 0.8
(plaintext: 85.67 → 75.17 MiB). Anonymous PSS is not consistently lower:
plaintext is 170.67 → 172.32 MiB and disposed is 274.53 → 281.43 MiB, while
typing is 435.70 → 431.16 MiB. The total-PSS difference must not be described
as a general JS/DOM heap reduction or proof that upstream leaks are eliminated.

This is warm-filesystem application-process PSS on an Intel Core Ultra 9 185H,
Linux 7.3.3-1-cachyos, GNOME 51.1/i915, virtual 960×720@60 Wayland display,
960×653 app viewport at DPR 1. The controller, compositor and external GPU
allocations are excluded. Ordinary host background load was not eliminated.
The presentation timing is a native update/present proxy, not optical scanout.
All scored apps exited normally and the private compositors survived to cleanup.

Full per-process values, hashes and traces:
`artifacts/servo-0.8-migration/performance.json` and
`artifacts/monaco-resource/servo08-compare-*-native.json`.

Artifacts: `artifacts/servo-0.8-migration/`. These are local execution evidence,
not shipped product files or a clean-machine release certification.

## Limits

This is selected Linux GNOME/Wayland acceptance, not complete web-platform
conformance, full Monaco or VS Code compatibility, a physical IME session,
Hyprland layer-shell execution, Windows/macOS support, or endurance testing.
The layer-shell feature was compiled but the native gates used ordinary app
windows. General module-script/worker fetch-failure teardown and long-running
memory budgets remain separate work. No native shared-memory backend or Hermes
DOM path was added by this migration.
