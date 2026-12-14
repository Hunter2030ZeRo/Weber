# Return free allocator pages after Worker teardown

Linux/glibc application windows, 2026-11-09. The same 500-line Monaco application
now returns unused native allocator pages after dedicated Workers release their
runtimes. In four interleaved fresh processes per variant, median settled PSS
fell **768.91→604.25 MiB after typing and 30 editor replacements**, and
**565.85→354.28 MiB after explicit editor/model/Worker disposal**. This improves
settled memory; it does not establish a lower peak or a whole-app memory budget.

The [previous increment](monaco-resources.md) fixed idle Worker threads not
exiting. Both sides of this comparison include that fix. Only the existing
`WEBER_RECLAIM` switch differs, so this comparison isolates reclamation policy.
The UI fixture, TypeScript services, model text, native input and executable are
identical. There is no application-specific Monaco branch in the runtime.

## App hints for document-heavy windows

On Linux with glibc, the native window `info` reply advertises
`memoryRelease: true`. After dropping a substantial working set, an authorized
caller can send `{ "op": "memory.release" }` through the existing native channel
for its own window. The hint joins the coalesced background queue used by
Worker teardown. A successful reply acknowledges the hint. It cannot guarantee
a reduction in RSS. Avoid per-frame and per-keystroke requests.
`WEBER_RECLAIM=0` disables this queue as well.

The separate opt-in environment setting `WEBER_COMPACT_HEAP=1` changes
SpiderMonkey collection scheduling at startup. The zone and malloc threshold
bases are 12 and 16 MiB. Low-frequency growth is 120%, with high-frequency
growth between 120% and 150%. The zone floor is set by the ordered Servo patch
`servo-compact-heap.patch`. The other parameters use existing Servo preferences.
This leaves the maximum heap size, rooting, incremental mode and compaction
mode unchanged. Earlier collection can add pauses. Compare against
`WEBER_COMPACT_HEAP=0` under your workload. The measurements below predate
these application hints.

## Interactive desktop applications

Set `WEBER_INTERACTIVE=1` when launching the renderer to let foreground
keyboard and IME events request a render in the current script turn. This
keeps the normal event queue, ordered dispatch and coalescing. The line-wheel
path also supplies the display refresh rate when available. Unknown rates
use the usual fallback. Pixel-wheel handling is unchanged.

With **both** `WEBER_INTERACTIVE=1` and `WEBER_COMPACT_HEAP=1`, Weber also
uses the following policy.

* The malloc scheduling base becomes 20 MiB to leave more headroom for an
  input burst. Growth stays at 120% even during frequent collections.
  The zone floor stays at 12 MiB. Automatic collections can still interrupt
  long uninterrupted work.
* After 32 wheel or keyboard events (including releases) in a burst,
  the script thread arms one wakeup. Any input postpones the check
  until 215 ms of input quiet. The wakeup never runs JS itself. Between
  turns, if no render is pending, the thread calls `JS_MaybeGC`.
  SpiderMonkey examines pending requests and per-zone GC and malloc heap
  pressure. The number of nursery collections no longer forces a full GC.
* An actual major collection is still synchronous and can delay arriving
  input. Keep incremental GC off. The [pinned Servo preferences](https://github.com/servo/servo/blob/4e136d8ef31b7c4748fbfac606ca463f3efd7537/components/config/prefs.rs#L291-L296)
  warn that the pre-write barriers needed to preserve live references
  during incremental marking are incomplete. Reducing the slice budget
  does not supply those barriers. The timer retains no document pointers.
* On glibc Linux, the renderer sets a fixed 128 KiB trim threshold early
  in startup to prevent transient large buffers from raising allocator
  thresholds. It also limits glibc to four arenas to reduce per-thread
  fragmentation. This does not change the number of workers. The settings
  are local to the renderer. Explicit trim/mmap thresholds and glibc malloc
  tunables disable this tuning. Explicit arena settings override the cap.

Leave `WEBER_INTERACTIVE` unset or set it to `0` to disable these changes.
Neither hint enforces a memory ceiling or exposes an API to page scripts.

## Controlled attribution before changing the runtime

The old runtime's allocator reporter showed reserved space rising while its
allocated count fell after editor replacement. A separate experiment used that
unmodified executable, source
`8aa0dbd76442c0cc1ed37d4af8c369d72be26d304ad94c3634b46afcd5520bdf`, in three
fresh private Wayland processes. It deliberately omitted the typing block.

A diagnostic-only preload constructor added one control thread to the owned
application. Private FIFOs requested either a no-op or `malloc_trim(0)` and
returned the result, duration and allocator counters. It did not interpose on
allocations, request JS collection or alter host/global allocator settings.
Within each process the no-op preceded the trim at each checkpoint:

| Checkpoint | No-op PSS change | PSS returned by trim | Trim wall time |
| --- | ---: | ---: | ---: |
| After 30 editor replacements | 0 to +0.012 MiB | 165.08–173.22 MiB | 12.29–13.89 ms |
| Explicit disposal, after the earlier trim | 0 MiB | 46.21–51.05 MiB | 5.50–5.67 ms |

This establishes a reclaimable allocator-page component. It does not establish
that all remaining memory is unused, or that the reserved virtual address space
will disappear. The diagnostic thread/preload results are excluded from default
path performance measurements. The helper is not linked, installed or enabled
in the production runtime. Local experiment source and raw results are under
`artifacts/worker-reclaim/allocator-probe.*`.

## Runtime change

The pinned Servo tree now sends `DedicatedWorkerRuntimeReleased` after
`clear_js_runtime()` has removed owned worker infrastructure and dropped the
runtime. The channel is cloned before teardown; no DOM global is accessed
afterward. This is a small local Servo extension, shipped as the nineteenth
ordered patch, `servo-worker-resource-release.patch`.

Servo routes the notification through a surviving WebView's native delegate.
The ordinary Weber application-window delegate sets one pending bit. Its normal
command drain consumes that bit without a second host wakeup and schedules the
existing reclaimer. Signals for removed views can be ignored; the existing
non-final-window-close policy remains in place. Last-window shutdown uses normal
host teardown. The separate layer-shell host is unchanged.

The existing single lazy housekeeping thread coalesces requests through its
bounded channel, waits for 750ms quiet or at most two seconds of continued
requests, calls `malloc_trim(0)`, then blocks waiting for another request. There
is no periodic housekeeping timer and no thread before a release requests one.
Shutdown cancels pending work and joins it. The operation returns already-free
glibc pages; it does not force GC, discard live DOMs or replace the allocator.
`WEBER_RECLAIM=0` disables both window and Worker reclamation.

The notification carries only native lifecycle metadata over Servo's existing
thread messaging path. There is no new process, bulk payload, JS host capability
or public SDK change. The [transport policy](transport-policy.md) is unchanged.

## Same-binary application comparison

One scored fresh application per invocation, with one unscored warmup each.
Order: **off/on/on/off/off/on/on/off**, four scored processes per variant.
Each invocation runs the original resource workload: 500-line plaintext editor,
actual TypeScript Worker diagnostics, 80 OS key presses, 30 editor replacements,
and explicit final disposal. Six-second idle sampling windows follow two seconds
settling. Values are nearest-rank medians of per-process phase medians; ranges
are across processes, not independent observations from correlated smaps samples.

| Metric | Reclamation off | Default on |
| --- | ---: | ---: |
| Initial plaintext PSS | 249.56 MiB | 248.83 MiB |
| TypeScript-ready PSS | 445.50 MiB | 450.98 MiB |
| Post-typing/replacement PSS | 768.91 MiB (766.00–780.22) | 604.25 MiB (603.55–609.55) |
| Explicit-disposal PSS | 565.85 MiB (565.43–573.22) | 354.28 MiB (352.13–361.94) |
| Spawn→first post-ready native present | 863.15 ms (857.59–866.16) | 867.84 ms (864.83–880.98) |
| Native typing CPU, one logical core =100% | 39.26% (38.92–39.57) | 39.32% (38.70–39.69) |

Median settled reductions are **164.66 MiB** and **211.56 MiB**, passing the
predefined **64 MiB reduction at both checkpoints**. That is a relative regression
guard for this finite workload, not a production RAM budget or a zero-leak claim.
Startup and typing CPU show no improvement here. Four observations do not
establish performance equivalence or a general regression from small differences.
The scored typing block precedes teardown and does not itself test overlap with trim.

A separate contention screen immediately followed the 30 replacements with
80 OS key presses, without the settling wait. After one unscored warmup per
variant, three scored fresh processes per variant verified the exact resulting
text and all 80 native post-update presentations. Every enabled run records an
actual reclamation inside its typing interval; disabled runs record none.
Per-process input/presentation proxy p95 values were **14.18–14.49 ms off** and
**14.13–14.51 ms on**, maxima **16.00–17.21 ms off** and **15.71–16.32 ms on**.
This selected screen found no input loss or clear latency increase; it is not
statistical equivalence, physical-keyboard/optical latency or a worst-case bound.
Allocator-lock contention remains possible in other workloads despite running
trim off the UI thread. The separate screen's code and results are local
`artifacts/worker-reclaim/input-overlap.*`; it is not part of the default SDK.

There are 32 Worker-runtime release notifications in every scored process and
Worker thread counts remain **1→2→2→2→0** across the five phases in both variants.
Each enabled scored process performs two reclamations; disabled processes perform
none. Reclamation wall time across eight calls is 5.09–17.59 ms, median 6.21 ms.
The single housekeeping thread is included in process CPU/memory accounting.

The actual client viewport is 960x653 at DPR 1 on private GNOME Shell 51.1,
960x720@60 virtual monitor, Intel Core Ultra 9 185H/i915, Linux 7.3.3-1-cachyos.
Only the application process is counted; the sampler rejects unexpected child
processes. `/proc/smaps_rollup` samples every 250ms and process utime+stime include
all application threads. No build or other native suite ran alongside scored
processes. No engine reporter, preload, forced GC, allocator replacement,
global cache drop or power-policy change. Other host background activity remains.
Compositor/external GPU memory and controller CPU are excluded. CPU tick resolution
is 10ms; zero measured idle ticks do not establish zero work. Startup and input
presentation markers are native-buffer proxies, not optical scanout.

## Validation and reproduction

Final source/build SHA-256:
`5f27f1d7646d6f0cde58176a37f206b7860f331fb1f5f4955a9b3e491f3dcdce`.
Release, locked/offline, `layer-shell`, SpiderMonkey JIT; `aotAvailable:false`.
This historical comparison used Servo `aac43a3f31a259f04a574f5ec4e959c943ad7cc7` (v0.7.0). The current runtime migration and fresh comparison are recorded in [Servo 0.8 migration](servo-0.8-migration.md). SDK/runtime
remains 0.6.0-alpha.5; no release published. Build information advertises
`memoryReclaimPolicy: glibc-window-worker-release` on Linux/glibc.

- Nineteen ordered patches reproduce pristine pinned sources plus local changes.
- Root formatting, harness syntax checks and 29 Rust regression tests pass.
- Native Worker lifetime cases pass with reclamation enabled and disabled:
  idle, busy infinite loop, immediate termination, self-close and nested workers.
  All 18 runtime release notifications arrive; the enabled burst coalesces to one
  reclamation. No reclamation occurs before release or with the policy disabled.
- Closing the owning window while another worker executes an infinite JS loop
  exits normally in both configurations.
- All eight same-binary resource measurements exit normally and pass the memory
  reduction guard. Private compositor lifetime is recorded separately.
- The separate input/reclamation overlap screen passes as described above.
- Original Monaco regression still passes **8/8 API checks** plus native ASCII,
  undo/redo, actual Fcitx5 Hangul composition, selection replacement and final-jamo
  deletion on **HTTP, live Vite and relocated package**, on the same final build.

From the Weber checkout, with the performance fixture dependencies installed:

```sh
node scripts/monaco-resource-workflow.mjs
cargo build --release --locked --features layer-shell --target-dir target/optimized --offline
python3 scripts/check-servo-patches.py
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/worker-lifetime-native.mjs
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS WEBER_RECLAIM=0 dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/worker-lifetime-native.mjs
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/worker-reclaim-benchmark.mjs
```

`scripts/monaco-resource-native.mjs` also supports `WEBER_REPORT_PREFIX` to retain
separate reports/traces; prefixes are limited to lowercase letters, numbers and
hyphens. The comparison runner verifies equal executable/source hashes and asset
manifests, exact typed text, normal exits, expected Worker counts and release
notifications, and actual reclamation only in enabled runs. Keep builds and
other native suites outside scored measurements.

Raw comparison, per-invocation logs, lifetime results and display status are in
`artifacts/worker-reclaim/`. Its `comparison.json` references the eight detailed
reports and traces under `artifacts/monaco-resource/reclaim-*`.
`monaco-regression.json`, `input-overlap.json`, `unit-tests.log`, `patches.json`
and `verified-results.json` record the final regression/provenance checks.

Main-document JS/cache reachability, TypeScript processing costs and startup,
longer endurance, physical keyboard and other compositor/OS/allocator validation
remain work. This reduces settled native allocator retention after teardown;
the live editor/language service and repeated-editor high-water memory remain
substantial. It does not establish an Electron/native-GUI/AOT advantage, a
Code-OSS port, or native shared-memory/binary backend integration.
