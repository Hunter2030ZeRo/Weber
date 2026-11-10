# Offset queries and release optimization

Workload: actual Monaco 0.57.0 on Servo 0.8 / SpiderMonkey JIT. This increment
keeps the editor, TypeScript service, input rate and rendering behavior enabled.
There is no Hermes/AOT path or new IPC process in this work.

## Measured bottleneck

A short native reproduction starts the unchanged 500-line Monaco resource app,
starts its real TypeScript Worker, settles, and sends 80 OS keypresses. The
baseline used 2,420 ms process CPU over 6,128 ms wall time (39.49% of one core).
Surviving-thread scheduler deltas attributed approximately 1,023 ms to the UI
script thread, 781 ms to the TypeScript worker and 221 ms to the native main
thread. This short run includes per-change test telemetry; it is not a general
production CPU budget.

A separate 499 Hz user-space `cpu-clock:u` profile collected 1,027 samples with
zero lost samples. Native layout functions account for roughly 12% of samples;
stacking-context construction is the largest named native self-time function.
Much of the remaining work is JS/JIT/GC. JIT addresses were not symbolized to
individual JS functions, and release-stack unwinding is incomplete, so this is
a lead for isolating native work rather than a complete call graph.

Increasing the existing serial-DOM limit to 4,096 did not show a win in a short
trial; the default remains 256. No JS/TypeScript feature was disabled to improve
the score.

## Engine change

Previously `offsetWidth`, `offsetHeight`, `offsetParent`, `offsetLeft` and
`offsetTop` all used the same offset-parent query. That query prepares the
stacking-context/scroll tree, calculates cumulative positions and sticky
offsets, finds the parent and produces both a node and a rectangle. Dimension
getters discard the node and position; `offsetParent` discards the rectangle.

The twentieth ordered patch, `servo-offset-queries.patch`, separates these
requirements:

- Width/height read the first fragment's local border-box size.
- Parent identity uses the existing offset-parent fragment selection algorithm.
- Left/top retain the spatial-tree/scroll/sticky calculation.

Both new queries still flush pending style and fragment layout, including
ancestor layouts. They avoid spatial-tree construction only when their return
value does not require it. No geometry/DOM cache or retained mirror is added.
Rendering and later position queries still build any dirty spatial tree.

The mapping deliberately preserves the existing first-fragment behavior for
boxes, floats, layout roots and positioning fragments. This does not claim to
fix all fragmented-inline or body offset-size conformance issues in Servo.

## Focused native regression

`scripts/offset-geometry-native.mjs` checks 20 properties, including border/padding
size, transform exclusion, a transformed client rect, pending size changes,
display:none, fixed position, scrolling, detachment/reattachment, hidden
ancestors, table parent selection, flex layout, vertical writing and
display:contents. After repeated size-only queries it changes position and
requires fresh `offsetLeft` and `getBoundingClientRect` results.

The focused cost probe creates 1,500 other boxes, changes a transform 300 times,
and reads width, height and parent after each change. This intentionally
isolates query overhead; it is not a representative typing speedup or a frame
throughput test. The baseline passed the semantics but failed a diagnostic
100 ms budget (229.58 ms with the final 20-case fixture). The preliminary
13-case fixture measured 219.82 → 5.97 ms after the engine change. Repeated
results and whole-app comparisons are recorded below.

## Terminated module Worker regression

The full resource comparison stopped twice in the original baseline during
30 editor replacements. Its module worker could report `uncaught exception:
undefined` after `terminate()` interrupted module initialization. Those failed
runs remain recorded; they are not discarded as performance outliers.

`scripts/worker-interrupt-native.mjs` isolates classic/module initialization and
message-handler interruption while retaining every Worker wrapper. The original
build wrongly forwards all ten interrupted module initialization errors. Patch
21, `servo-worker-terminated-errors.patch`, checks the parent Worker termination
state before forwarding a queued error, matching the existing message delivery
guard. In the rebuilt executable all 80 interruption cases pass with no spurious
errors, while two intentional errors from live Workers are still delivered.
There is no blanket suppression of Worker or window errors.

The original full Monaco resource test also passes after the fix: warmup plus
one scored process, native typing, 30 editor replacements and explicit disposal.
This validates that scenario; it is not a repeated lifetime/memory comparison
against the faulty baseline or a whole-application leak proof.

## Rejected compiler setting

Portable Rust ThinLTO was built and evaluated separately. It kept CPU instruction
target, JS JIT settings, optimization level and unwind behavior unchanged. Four
fresh scored processes per build followed an unscored warmup in balanced order;
all had 80 exact OS keypresses and at least 75 native presentation acknowledgments.
No build, profile recording or other native suite ran alongside scored trials.

| Short typing diagnostic (p50 across 4 processes) | Baseline | Offset only | Offset + ThinLTO + Worker fix |
| --- | ---: | ---: | ---: |
| Process CPU, one core = 100% | 38.71% | 39.22% | 38.54% |
| Editor first native presentation | 973.66 ms | 961.53 ms | 970.93 ms |
| PSS after idle settling | 457.87 MiB | 464.16 MiB | 464.10 MiB |
| PSS checkpoint after typing | 572.50 MiB | 581.33 MiB | 577.78 MiB |
| Per-process input-presentation p95 | 15.34 ms | 15.31 ms | 15.09 ms |

CPU ranges were 38.02–38.92%, 39.21–39.91% and 38.46–38.72%, respectively.
These results do **not** establish a whole-editor CPU or memory improvement.
ThinLTO failed the pre-recorded adoption threshold (at least 3% relative typing
CPU reduction or 8 MiB lower PSS, with startup within 10%). Its executable was
also larger, 157.91 MiB versus 155.39 MiB for the baseline. The setting was
removed; the final release uses the existing compiler profile.

The focused 300-mutation query probe ran four fresh processes per build:

| Query probe | p50 | Range |
| --- | ---: | ---: |
| Baseline | 230.24 ms | 226.89–238.24 ms |
| Offset only | 5.97 ms | 5.96–5.99 ms |
| ThinLTO candidate | 5.33 ms | 5.28–5.34 ms |

The retained query change reduces this deliberately isolated cost by about
38.6 times without ThinLTO. All 20 geometry checks pass in all 12 processes.
It is retained for applications repeatedly querying dimensions/parent after
style changes; it is not evidence that Monaco's total input CPU is lower.
The offset-only whole-editor CPU p50 is 1.3% higher and its after-typing PSS
checkpoint 8.8 MiB higher than baseline in this comparison. Neither difference
is silently reported as a saving, and no causal explanation is claimed from
these few process samples.

## Final validation and resource comparison

Final release source fingerprint:
`5452e283d8d655a7ff57d81a9073c525656bc8342d37578489554dc9cbef8d9b`.
The default-profile executable is 155.50 MiB (155.39 MiB baseline).

- `cargo build --release --locked --features layer-shell --target-dir target/optimized --offline`: passed.
- The corresponding release unit suite: **29 passed**.
- Ordered patches: **21**, clean reapplication matches the compiled checkout.
- Root formatting and whitespace checks: passed.
- Final native suites: **11 passed**, all recording that same fingerprint:
  geometry (20 cases), primitives, Range, wrapping, storage, native Korean IME,
  native editing, Monaco through HTTP/Vite/packaged assets, Worker interruption,
  Worker reclamation enabled and disabled.

One final Monaco attempt completed HTTP/Vite checks but lost the private GNOME
compositor during the packaged case. The compositor exit record is **SIGSEGV**;
this was not accepted as a passing Weber run. Its logs/result are retained in
`failed-final-monaco/`. A new private session reran the Monaco stage unchanged
and passed all three modes, then the remaining Worker suites passed. This is an
isolated-session validation, not a physical keyboard/host-session acceptance.

The final default-profile executable also passed the original full resource
runner (one warmup plus one scored process), including 30 editor replacements
and explicit disposal. Its six-second phase medians were 248.05 MiB PSS /
0.66% CPU at plaintext idle; 454.39 MiB / 0.82% with the TypeScript service idle;
512.63 MiB / 39.46% during typing; 596.67 MiB / 0.97% after 30 replacements;
and 353.18 MiB / 0% after explicit disposal. One process is a scenario check,
not a balanced optimization comparison. Retained Monaco/module state remains.
Raw evidence: `artifacts/monaco-resource/opt-final-native.json`.

After removing ThinLTO, a separate final comparison used one unscored warmup
per version and four fresh scored processes per version in balanced order:
`baseline / final / final / baseline / final / baseline / baseline / final`.
The baseline and final executable fingerprints are checked against their own
source snapshots. Each process verifies all 80 input changes and at least 75
native presentations. The final source fingerprint stays unchanged throughout.

| Final comparison (p50 across 4 processes) | Baseline | Final default release |
| --- | ---: | ---: |
| Process typing CPU, one core = 100% | 37.69% | 37.80% |
| First editor native presentation | 977.14 ms | 970.75 ms |
| PSS after idle settling | 460.22 MiB | 459.01 MiB |
| PSS checkpoint after typing | 572.29 MiB | 571.29 MiB |
| Per-process input-presentation p95 | 15.05 ms | 14.68 ms |

Typing CPU ranges overlap: 37.36–39.28% baseline and 36.99–39.61% final.
After-typing PSS ranges also overlap: 570.58–573.85 MiB versus
567.79–574.27 MiB. Therefore this increment establishes **no material whole-editor
CPU, memory or latency reduction**. Its verified benefit is the isolated query
cost; its other retained change fixes a deterministic Worker lifecycle bug.
The final geometry correctness suite passes all 20 cases with a 6.09 ms query
probe, consistent with the offset-only repeated result. Four processes are too
few to infer that the small startup difference generalizes.

Evidence: `final-comparison.json`, `native-validation.json`,
`build-info-final.json`, `source-final.json`, `unit-tests-final.log` and
`geometry.json` under `artifacts/monaco-optimization/`. Raw traces and rejected
experiments remain local. No benchmark gate was relaxed to produce a pass. Local diagnostic code,
source snapshots, executables, raw counters and profiles are in
`artifacts/monaco-optimization/`. `typing-comparison.json` and
`geometry-comparison.json` retain the three-build experiment above;
`thinlto-rejected-weber` preserves the rejected executable. The final build
comparison is recorded separately in `final-comparison.json`.

Measurement scope: Linux, private headless GNOME Wayland, disposable session bus
and user directories, 960×720@60 virtual monitor with the actual native Weber
window and unchanged Monaco/TypeScript app. The application process CPU includes
all its threads; sampling controller, compositor, input method and external GPU
allocations are excluded. The short diagnostic uses individual PSS checkpoints,
not six-second phase medians from the full resource runner. Startup is spawn to
first editor-associated native presentation, not a cold-cache or optical scanout
measurement. Input latency is a native event/presentation proxy. Four processes
per variant do not establish statistical confidence or broad workload coverage.
No Electron, native-GUI, Windows, macOS or Hermes/AOT comparison is claimed.
