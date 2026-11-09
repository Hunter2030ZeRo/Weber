# Large application porting — Weber development direction

Source audit: 2026-11-09. This is a framework development plan and a bounded
compatibility workload, **not a completed VS Code or Electron port**.

The current priority is Weber as a general application framework. Further
Simulacrum feature work is deferred. Hyprland/layer-shell remains an optional
downstream integration; ordinary applications must not acquire that dependency.
Keep Servo/SpiderMonkey JIT as the UI runtime and keep Static Hermes off this
development path. Preserve Windows/macOS as framework targets without claiming
their native hosts are implemented.

## The porting boundary

VS Code separates its browser workbench from native application services and
extension hosts. Its local/remote extension hosts run Node.js; its web extension
host runs in a browser Worker. Supporting a browser workbench therefore does not
establish desktop extension compatibility. Microsoft's sandbox migration also
describes moving Node work out of the renderer and using message ports for IPC.

Use these existing boundaries when investigating a Code-OSS source port:

1. Servo renders the existing HTML/CSS/JS workbench. Do not rewrite an imitation
   editor and count it as a VS Code port.
2. A separate adapter implements the application's platform services against
   Weber. Keep this outside the general UI API; do not present an incomplete
   `electron` module as drop-in compatibility.
3. File, process, terminal and extension services live outside the DOM realm.
   Bun remains an optional backend. A Node-based extension-host adapter is a
   possible compatibility route to evaluate against actual dependencies, not
   a new mandatory UI runtime or a claim that Bun runs all extensions.

The current Rust host and Servo are in the same process. A capability token and
an app-owned Bun child do not provide renderer process sandboxing or recovery.
These remain separate framework requirements.

## Current gaps from the checked-out source

| Area | Current implementation | Work required for a large editor |
| --- | --- | --- |
| Frontend toolchain | Vite, TS and ordinary DOM frameworks; SDK forces one IIFE UI entry and owns Rollup input/output | Explicit ESM/multiple-chunk contract, workers and module resource resolution; test dev and packaged paths separately |
| Packaged resources | `src/assets.rs` validates and reads every asset during startup; each response clones its bytes; 16 MiB/file, 64 MiB total, 1,024 entries | Measured lazy resource loading with integrity/path guarantees, bounded caching and representative cold-start tests; raising quotas alone is insufficient |
| Browser primitives | Fixed primitive/Range/wrapping gates pass; native WebCrypto; real Monaco 0.57.0 initial checks and Hangul input pass on HTTP/Vite/packaged paths | Broaden editor/input/accessibility/worker-lifetime coverage and measure the real workload |
| Backend transport | `sdk/backend.ts` / `src/backend.rs`: named JSON calls, subscriptions, bounded queues; invokes poll only while pending | Versioned binary/streaming transport, backpressure, ownership, cancellation and per-window teardown; browser MessageChannel passing is not native IPC support |
| Workspace files | Portal-selected UTF-8 files up to 256 KiB, JSON app store | Folder/workspace handles, binary/large files, directory operations, atomic writes, external watching and error/recovery semantics |
| Developer processes | One packaged Bun backend with named exports; its code can use process APIs | Public app-owned process service, stdin/stdout/stderr streams, cancellation/lifetime; PTY and LSP/debugger integration |
| Extension ecosystem | No VS Code extension host/API adapter or extension packaging acceptance | Distinguish web extensions from Node extensions, native addons and V8/Electron-specific dependencies; test representative real extensions |
| Reliability/platforms | Linux/Wayland alpha; no renderer recovery or accessibility certification | Failure containment, accessibility, focus/IME, output scaling, and Windows/macOS graphics/input/system/package implementations |

These are source findings, not fresh certification of older alpha features.
In particular, a successful small DOM demo or a static feature-presence check
does not establish Monaco or full workbench compatibility.

## Implementation sequence and acceptance

### 1. Renderer primitives and real Monaco workload

First run the fixed `weber-large-app-primitives-v1` workload in actual native
Servo windows at both an HTTP control origin and the packaged app origin.
Every required case must execute; missing results, exceptions, timeouts and
engine panics fail the strict gate. A baseline report may record failures but
must retain `passed: false`.

Then pin a published Monaco version and its dependency lock before adding the
actual editor workload. Require actual text entry and Hangul composition,
selection, undo/redo, scrolling, search, resize and JS/TS worker diagnostics.
Test both Vite development and relocated packages. Record startup, process-tree
memory, idle/typing CPU and repeated editor/worker disposal on the same workload.
No Monaco integration has been built or certified by the primitive test alone.

### 2. General workspace and transport services

The user-approved [transport policy](transport-policy.md) minimizes process
boundaries: direct/shared data in-process, shared memory and file mappings for
large isolated payloads, and pipes for small control messages. This is a design
constraint, not a claim that the current JSON backend already implements it.

Design the binary/streaming boundary before implementing it. Keep ordinary JS/TS
SDK calls simple and retain the existing JSON API for small values. Define size
budgets, backpressure, cancellation, ownership and shutdown behavior rather than
silently base64-encoding large files through the old call path.

Build a small real workspace workload with binary file roundtrips, directory
watching, atomic saves, external edits, process streams and a PTY. Demonstrate
LSP traffic and cancellation without blocking UI input. This is general Weber
functionality, not a mandatory IDE API for every application.

### 3. Fixed Code-OSS source-port experiment

Pin a Code-OSS commit only after the Monaco gate is usable. Identify each
platform-service adapter from that exact source tree. Require the real workbench
to open a local workspace, edit/save files, run a terminal and load a selected
extension. Report web and Node extension results separately. Do not equate a
remote web workbench or an editor-shaped test application with a desktop port.

This stage is an experiment to identify remaining framework gaps; it is not a
promise that an unmodified Electron binary can run in Weber.

## Primitive workload reproduction

The workload uses the checkout SDK and the existing pinned Vite/TS installation
in `app/node_modules`. It adds no browser API shim or external editor dependency.
It is independent of the previous dated WPT/AOT profile, which remains unchanged.

```sh
node scripts/large-app-workflow.mjs
cargo build --release --locked --features layer-shell --target-dir target/optimized --offline
env -u IBUS_ADDRESS -u FCITX_DBUS_ADDRESS dbus-run-session -- \
  node scripts/headless-wayland.mjs scripts/large-app-native.mjs
```

Use `--record-baseline` on the final script only when deliberately recording an
incomplete/failed baseline. That mode does not turn the report green. The strict
default exits nonzero if any origin/case fails. The runner uses only its newly
created private GNOME/Wayland display and bus, with no host desktop input.

The profile and SHA-256 are under `compatibility/large-app/`; generated fixture,
manifest resource types and native results are in `artifacts/large-app/`.
The checks cover selected behavior: a 32 KiB buffer detach/roundtrip, port
ownership/close, worker messaging, module imports, an empty Wasm module,
IndexedDB transaction/binary roundtrip, Canvas 2D, live Range geometry and
ResizeObserver. They do not measure native IPC copying or certify arbitrary
Wasm modules, persistent database lifetime, rich editing or physical input.

## First increment: historical baseline at `3660fe4`

2026-11-09, Linux x64, actual native Servo windows inside a newly owned headless
GNOME/Wayland session. Checkout SDK with Vite 7.1.12 / TypeScript 5.9.3; release
host built with `--locked --features layer-shell --offline`, no Hermes runtime.
This is a source increment, not a newly published npm release.

- Servo revision: `aac43a3f31a259f04a574f5ec4e959c943ad7cc7`.
- Source/build fingerprint at that increment: `de0919789bcb0d4cdfcb651decdcd07141706b300dad01670d694aede978518c`.
- Locked profile hash: `09e44afc18c06be6783d0be07e8abf03155b65762032c97aaa226ca9c0e04dec`.
- That increment matched its source fingerprint and reproduced the ordered Servo
  patches from pristine pinned sources.
- Its native result was **11/13 pass** on each origin, `passed: false`, and
  strict exit 1. The current `artifacts/large-app/native.json` is regenerated by
  subsequent runs; see the next increment below for its current result.

Implemented and verified:

1. `servo-message-port-lifetime.patch` makes closing an already detached port
   harmless. The sending object no longer belongs to its former global after
   transfer. The regression closes that sender repeatedly and verifies the new
   owner still receives messages. It also covers repeated cleanup and worker
   port transfer/echo.
2. The SDK now emits JavaScript MIME for `.mjs` and `application/wasm` for
   `.wasm`. Packaged dynamic/module-worker imports and Wasm streaming execute
   with those actual manifest types, using the same bytes as the HTTP control.

The existing unmodified runtime (`a2a7b1f8f9a04f1f37e10a1b58cafeb130f55301611c07ed8ae73b011cf6e50e`)
was rerun against the **same final profile and fixture**. Both origins panic at
`transferred-port-close`; later cases do not execute. That negative control is
preserved in `artifacts/large-app/before.json` and `before-*.log/jsonl`. It is not
reported as a completed compatibility run.

Passing cases: MessageChannel, 32 KiB buffer transfer/detach, transferred-port
close/ownership, classic Worker, Worker port transfer, module Worker with an
import, dynamic import, Wasm instantiation/streaming, Canvas text/pixels and
ResizeObserver delivery. These results do not certify native binary IPC.

Failures at that increment, retained as subsequent requirements:

| Case | Observed result | Next implementation boundary |
| --- | --- | --- |
| `indexeddb-binary` | `indexedDB` is undefined on both origins; Servo's `dom_indexeddb_enabled` default is false | Design/test per-app origin and storage-directory isolation, persistence, deletion and upgrades before enabling it. The packaged document then reported origin `null`; do not assume a stable durable origin. |
| `range-geometry` | Selected text reports zero bounds and no fragments while its containing element has real bounds `(20,20,100,23.27)` | Implement text-range layout queries using real text fragments, UTF-16 offsets and shaped glyph/line positions; test wrapping, bidi, transforms and scroll. Do not substitute a parent element's box. |

Source inspection explains the Range failure: `Range::client_rects` at that revision
asked for node border boxes and marked partial-text handling as a FIXME;
`Fragment::cumulative_box_area_rect` excludes `Fragment::Text`. This is a renderer
implementation gap, not evidence of a working rich-editor selection API.
Monaco, Code-OSS, extension hosts, PTY/workspace services and resource advantages
have not been implemented or measured by this increment.

## Second increment: historical storage/geometry state at `9eceea5`

The original locked 13-case workload now completes **13/13 on both HTTP and
packaged origins**. This does not change the locked workload to remove failures.
New acceptance fixtures exercise persistent app storage and additional text
geometry. At that increment, the extended Range gate remained red on `overflow-wrap:anywhere`;
normal word wrapping has real multi-line fragment geometry.

See [Range/storage implementation and validation](range-storage-validation.md)
for the source fingerprint, exact results, commands and limitations. The
[transport policy](transport-policy.md) governs subsequent native services.
Monaco integration was not implied by those primitive results. The next
increment below exercises the actual dependency.

## Third increment: real Monaco and resolved emergency wrapping

[Implementation and final native validation](monaco-wrapping-validation.md)
records the actual pinned Monaco 0.57.0 workload, WebCrypto enablement,
emergency-wrapping fix and native IME event-order correction. The unchanged
Range gate now passes 13/13 on both origins, as does the new wrapping profile.
Monaco's eight API checks and real OS ASCII/Hangul input pass over HTTP, the live
Vite development server and a relocated packaged application. Existing browser,
persistent-storage and Hangul/Solid Workbench regression suites also pass on the
same final source fingerprint.

This is initial editor compatibility. Whole-editor semantics, accessibility,
pointer/wheel input, HMR, resource measurements and repeated worker reclamation
remain work. General workspace files/process streams and a future fixed Code-OSS
port retain the sequence above; there is no workbench or extension-host adapter
in this increment.

## Fourth increment: measured editor resources and Worker exit

[Resource results and termination diagnosis](monaco-resources.md) record a
separate 500-line Monaco workload with deferred TypeScript diagnostics, native
typing and 30 editor replacements. It exposed idle dedicated Workers remaining
blocked after `terminate()`. The runtime now wakes their existing control channel;
five native lifetime cases pass while retaining JS wrappers, and all four
measured app processes keep two active workers after replacements and zero after
explicit disposal. Original Monaco API/native Hangul tests still pass on all
three paths.

This establishes selected thread reclamation, not a memory budget: post-cycle
PSS remains about 771 MiB, and typing CPU about 39% of one logical core. Allocator
retention and JS/TypeScript costs require further attribution and optimization.
Workspace services, full editor semantics and Code-OSS remain outstanding;
the transport policy and direct in-process design are unchanged.

## Fifth increment: reclaim free pages after Worker teardown

[Worker memory reclamation](worker-memory-reclamation.md) connects a native
runtime-release notification to the existing coalesced Linux/glibc reclaimer.
Four interleaved fresh processes per variant, with the same executable and
unchanged Monaco UI, reduce median settled PSS from 768.91 to 604.25 MiB after
typing/replacements and from 565.85 to 354.28 MiB after explicit disposal.
Worker lifetime, busy-worker owner closure, native typing during reclamation,
and original Monaco API/Hangul regressions pass. The report separates the
diagnostic attribution experiment from default-path measurements.

Typing CPU remains about 39% of one logical core in this TypeScript workload;
live-language-service costs, main JS/cache behavior, longer endurance and
workspace services remain work. This adds no JS API or native bulk transport.

## Primary references

- [VS Code extension hosts](https://code.visualstudio.com/api/advanced-topics/extension-host)
- [VS Code web extensions](https://code.visualstudio.com/api/extension-guides/web-extensions)
- [VS Code process sandbox migration](https://code.visualstudio.com/blogs/2022/11/28/vscode-sandbox)
- [Monaco ESM integration](https://github.com/microsoft/monaco-editor/blob/main/docs/integrate-esm.md)
- [Code-OSS native service boundary](https://github.com/microsoft/vscode/blob/main/src/vs/platform/native/common/native.ts)
- [HTML MessagePort lifecycle](https://html.spec.whatwg.org/multipage/web-messaging.html#dom-messageport-close)

These links explain the architecture under investigation. Moving upstream
branches are not the locked source target for a completed port.
