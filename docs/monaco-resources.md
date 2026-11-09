# Monaco resources and dedicated Worker termination

Linux Wayland, 2026-11-09. A real resource workload exposed a Servo Worker
termination bug: idle workers stayed blocked after `terminate()`. The runtime
now wakes their existing control receiver as well as interrupting executing JS.
The native lifetime regressions pass. **Memory and typing CPU still need work**;
passing this measurement harness is not approval against a RAM or CPU budget.

This records the `b926d67` increment. The subsequent
[Worker memory reclamation report](worker-memory-reclamation.md) measures the
default policy that now also runs after Worker runtime release. Its same-binary
comparison is separate from the historical measurements below.

## Reproduction and fix

The first complete performance trial retained **30 additional OS worker
threads** after 30 editor replacements. Explicitly terminating every Worker at
the end still left 31 worker threads alive. File descriptors did not accumulate.

A smaller native HTTP page reproduced the defect without Monaco: create three
idle Workers, wait for their messages, retain their JS wrappers, then call
`terminate()` twice. All three threads remained in `futex_wait` after two seconds.
The same page on the fixed runtime leaves zero worker threads. No GC is forced.

The pinned Servo `Worker::Terminate` set its closing flag and requested a JS
interrupt, but did not wake the worker event loop's blocking channel selection.
An idle worker has no executing JS to interrupt. The existing global-teardown
path already sent `DedicatedWorkerControlMsg::Exit`; ordinary termination now
uses that same control channel. It remains asynchronous and retains the existing
global owner/join path. This adds no process, polling timer, forced collection
or public SDK requirement. The
[HTML termination algorithm](https://html.spec.whatwg.org/multipage/workers.html#terminate-a-worker)
requires stopping the worker independently of collecting its JS wrapper.

`servo-worker-terminate-wakeup.patch` is the eighteenth ordered Servo patch.
Bootstrap and the clean-apply checker include it. The pinned Servo revision
remains `aac43a3f31a259f04a574f5ec4e959c943ad7cc7`.

## Measured application

The separate `compatibility/monaco-performance` project pins Monaco **0.57.0**,
Vite 7.1.12 and TypeScript 5.9.3. It uses the normal checkout SDK build and a
relocated packaged application. The existing eight-case compatibility fixture
and its locked profile are unchanged. This is Monaco, not the Code-OSS workbench.

The initial editor holds 500 lines and uses plaintext, dark theme, 16px monospace,
automatic layout, default cursor behavior and disabled minimap. Monaco starts its
ordinary editor Worker during startup; only its TypeScript Worker is deferred.
The initial harness incorrectly expected zero workers and failed. That failed
assumption is retained separately; the corrected check distinguishes worker labels
and still rejects TypeScript initialization before it is requested.

The OS F7 command changes the model language, starts the actual TypeScript Worker,
requests diagnostics for a deliberate mismatch and observes diagnostic 2322 on
its native Worker reply. The model is then restored to 500 valid lines. The
typing block sends **80 OS A key presses in about 6.1 seconds**, verifies the exact
resulting editor text and records 80 post-update native presentations in each run.
F8 disposes/recreates the editor and its model 30 times, checking one live model
after every cycle. F10 disposes the last editor/model and explicitly terminates
all retained Worker wrappers. Shared workers are not assumed to stop merely
because an editor is disposed.

Hardware: Intel Core Ultra 9 185H, Linux 7.3.3-1-cachyos x86_64, GNOME Shell 51.1.
The private Mutter log selects the i915 render device. The virtual monitor is
960x720@60; the **actual editor viewport is 960x653 at DPR 1**. The desktop session
outside the private test is not the tested compositor.

## Results

One unscored launch followed by **four fresh scored processes**, warm filesystem.
Values below are nearest-rank medians of each process's phase median, with
the range across processes. Correlated memory samples are not independent trials.

| Phase | PSS MiB, median (range) | RSS MiB, median | CPU % of one logical core, median (range) |
| --- | ---: | ---: | ---: |
| Plaintext editor idle | 249.35 (241.63–251.06) | 297.84 | 0.49 (0.49–0.65) |
| TypeScript ready, idle | 446.91 (442.54–450.17) | 495.49 | 0.66 (0.66–0.82) |
| Native typing, TS services enabled | 516.22 (501.88–520.99) | 564.80 | 39.05 (38.12–39.55) |
| After typing and 30 editor replacements | 771.10 (768.26–772.90) | 819.68 | 0.82 (0.65–0.82) |
| Editor/model/workers explicitly disposed | 567.97 (567.75–569.54) | 617.26 | 0.00 at counter resolution |

- Spawn to first post-ready native editor presentation: **864.31 ms** median,
  range 862.70–879.13 ms. Rust-main timing excludes process creation/loader;
  the spawn timing above includes them. Neither measures optical scanout.
- First TypeScript diagnostic after the command: **1012.75 ms** median,
  range 1008.00–1036.08 ms. This includes worker initialization and language work,
  not just thread creation, and is separate from UI startup.
- Native input to next distinct post-acknowledgement presentation: per-process
  medians **3.72–10.54 ms**, p95 values **14.37–16.47 ms**. This is a proxy, not
  input-to-visible-pixel latency; an older in-flight scene can affect it.
- Worker threads in **every** scored run: **1 → 2 → 2 → 2 → 0** across the table's
  phases. Additional FDs and threads between TypeScript idle and the post-cycle
  checkpoint: **0 and 0** in every run.

Memory sampling uses `/proc/PID/smaps_rollup` every 250ms, six-second idle windows
after two seconds settling. CPU uses process utime+stime, including all its
threads; 100% is one logical core. At CLK_TCK=100, one tick in six seconds is
about 0.17%, so a zero result does not prove zero work. The script checks every
application thread's child-process list and fails if an unexpected child would
invalidate accounting. Unreadable main counters fail instead of becoming zeros.
The controller, compositor, external GPU allocations and input service are
excluded. Per-change telemetry adds work. No engine reporter, forced GC or
allocator policy change is enabled in scored runs. No build or other native suite
ran alongside those runs; ordinary host background activity was not eliminated.

The failed pre-fix resource trial recorded 882.30 MiB PSS post-cycle and 682.27 MiB
after explicit disposal. Its increase from TypeScript idle to post-cycle was
427.37 MiB, versus 320.99–328.67 MiB after the fix. **This increase includes typing
and editor replacements**, not replacements alone. The control has only one
scored process, so it is supporting evidence, not a statistical memory/CPU win.

## Remaining memory attribution

The fixed process still retains substantial memory. A **separate diagnostic run**
used the same built UI over HTTP, with no typing block, and opted into Servo's
existing memory reporter at four checkpoints. It is excluded from scored timings.

| Diagnostic checkpoint | PSS MiB | System heap allocated MiB | System heap reserved MiB |
| --- | ---: | ---: | ---: |
| Plaintext | 239.98 | 124.39 | 132.12 |
| TypeScript | 443.36 | 231.58 | 263.66 |
| After 30 editor replacements | 683.79 | 220.84 | 422.57 |
| Explicit disposal | 553.62 | 169.05 | 423.07 |

The post-cycle native allocated count decreased while reserved space increased.
That supports allocator retention/fragmentation as part of the remaining cost;
it does not establish that all remaining PSS is reclaimable. The existing host
reclaimer is scheduled by native window closure, not Worker termination. No
new trim policy or forced GC was introduced here. The surviving main JS heap
also grows, and TypeScript heap/code costs remain significant. Reachability,
longer endurance, GC behavior and a controlled reclamation experiment remain work.

Some per-DOM diagnostic entries for Range/canvas contained implausible values
near 2^64. They are **not summed or used for attribution**. Direct PSS/RSS and
the separate bounded allocator counters above remain distinct from those invalid
entries. Reporter overhead and possibly overlapping engine counters prevent
treating this report as an allocation/reachability census.

## Validation and provenance

Final source/build SHA-256:
`8aa0dbd76442c0cc1ed37d4af8c369d72be26d304ad94c3634b46afcd5520bdf`.
Release, locked/offline, `layer-shell`, SpiderMonkey JIT, `aotAvailable:false`.
Hermes is not initialized. SDK/runtime remains 0.6.0-alpha.5; no release published.

- All **18 ordered Servo patches** reproduce the build tree from pristine sources.
- **29 Rust tests** and the performance fixture's TypeScript check passed.
- **5/5 native Worker lifetime cases**: idle, infinite JS loop, immediate
  termination, self-close, and a parent with a nested idle worker. Three parent
  Workers per case retain all JS wrappers, repeat termination and post after
  termination. No OS worker threads remain, without GC. Polling plus a deliberate
  100ms stability wait is not an exact thread-termination latency measurement.
- Minimal original three-idle-worker reproduction now passes.
- The resource workload completes all phases in four fresh processes and exits 0.
- Original actual Monaco regression: **8/8 API checks** and native ASCII/Hangul,
  undo/redo, selection replacement and jamo deletion on **HTTP, live Vite and
  relocated package**. Those functional tests do not establish performance.
- Private compositor stayed alive until cleanup in each completed run. No host
  session input, configuration, global cache drop or power-policy change.

Local evidence under `artifacts/monaco-resource/`: `native.json`,
`worker-growth-before.json`, `worker-probe-before.json`, `worker-probe.json`,
`worker-lifetime.json`, `memory-diagnostic.json`, `monaco-regression.json`,
`unit-tests.log`, `patches.json`, `display-result.json` and the associated
JSONL/logs. The first zero-worker assumption failure is preserved separately.
The final regression display result is `monaco-display-result.json`.

From the Weber checkout:

```sh
npm --prefix compatibility/monaco-performance ci --ignore-scripts --no-audit --no-fund
node scripts/monaco-resource-workflow.mjs
cargo build --release --locked --features layer-shell --target-dir target/optimized --offline
python3 scripts/check-servo-patches.py
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/worker-lifetime-native.mjs
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/monaco-resource-native.mjs
```

`--trials=1` selects a shorter debugging run and records its smaller sample count;
default is four. `WEBER_HOST` can select another release runtime, but its source
fingerprint must match the current checkout. Keep builds and other native suites
outside scored runs. Physical keyboard, other compositors/OSes, full worker/WPT
conformance, Code-OSS, extension hosts and production resource budgets remain
separate. The [transport policy](transport-policy.md) is unchanged; this work
adds no native shared-memory or zero-copy backend.
