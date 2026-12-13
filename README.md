<p align="center">
  <img src="logo.png" alt="Weber" width="600">
</p>

<h1 align="center">Weber</h1>

<p align="center">
  <strong>Web interfaces. Native desktop applications.</strong><br>
  A desktop application framework built with Rust, Servo and the tools you already use.
</p>

<p align="center">
  <strong>Developer alpha</strong> · Linux / Wayland · SDK 0.6.0-alpha.5
</p>

<p align="center">
  <a href="#get-started">Get started</a> ·
  <a href="examples">Examples</a> ·
  <a href="https://hunter2030zero.github.io/Weber/en/">Documentation</a> ·
  <a href="https://hunter2030zero.github.io/Weber/ko/">한국어 문서</a> ·
  <a href="docs/beta-plan.md">Roadmap</a> ·
  <a href="LICENSE">License</a>
</p>

---

Weber lets you build desktop interfaces with **HTML, CSS and JavaScript/TypeScript**.
Vite handles development and bundling; Servo renders the interface inside native
windows owned by a Rust host. The runtime has no Electron or Chromium dependency.

The goal is a general-purpose GUI framework for applications of every size,
including developer tools and large workbenches. Development currently focuses
on a working Linux foundation, web compatibility, responsiveness and resource use.
The [large application plan](docs/large-app-porting.md) targets the foundations
needed for future Code-OSS/VS Code source ports; compatibility is not yet established.

## What works today

| Area | Available in the current prototype |
| --- | --- |
| Web UI | Vite, plain DOM, SolidJS, React, Vue, Svelte, Angular, TypeScript, development HMR, CSS animation and `requestAnimationFrame` |
| Windows | Multiple windows for the same app, titles, decorations, native drag/resize, minimize, maximize, fullscreen and state subscriptions |
| Storage | App-scoped directories and asynchronous persistent JSON storage shared across app windows |
| Text editing | Native input/textarea; basic `contenteditable` with selection and bounded undo/redo; Hangul composition and committed-word Hanja replacement |
| Clipboard | System text clipboard through the SDK and standard copy/cut/paste in focused native text controls and basic editable DOM |
| Text files | Desktop file chooser, UTF-8 open/save and cancellation through `@weber/sdk/files` |
| App lifecycle | Visible script errors and async close decisions for unsaved changes |
| System | Display/theme snapshots, desktop notifications and cancellable external URL handoff |
| Backend | Optional Bun or native executable with named calls, subscriptions, cancellation and bounded IPC |
| Distribution | Local npm SDK/runtime packages and relocatable Linux application bundles with generated desktop launchers |

**Platform status:** Linux x64 on Wayland is the implemented and tested target.
Windows x64 and macOS have experimental native backends. Native desktop validation is pending. Weber is a developer alpha,
with Linux x64 as the first npm distribution target.

Full rich-editor compatibility, accessibility and broader platform integration remain
on the [beta roadmap](docs/beta-plan.md). Clipboard and text files support
256 KiB UTF-8; app-store values support 1 MiB encoded JSON with a 16 MiB area
quota. File choosers receive the calling Wayland window through xdg-foreign
when the compositor supports it. See the [Linux foundation increment](docs/linux-foundation-05.md)
and the preceding [preview milestone](docs/linux-preview-milestone.md). Browser compatibility is measured
against a [selected, locked test profile](docs/compatibility-target.md), rather
than assumed to cover every web API or arbitrary Electron applications.
The [implementation status](docs/implementation-status.md) separates available
application features from beta requirements and downstream desktop-shell work.

## Get started

### Install from npm when the packages are available

```sh
npm create @hunter2030zero/weber-app@latest my-app
cd my-app
npm install
npm run dev
```

The initializer pins the SDK in the project. The first dev, start, or package
command installs the matching prebuilt runtime for the current OS and CPU and
stores it in the Weber cache. The same version is reused across projects.
See the [npm distribution guide](docs/npm-distribution.md) for registry setup,
release artifacts, and the local checkout workflow used during this alpha.

### 1. Build Weber from source

Use a Linux Wayland session. Building from source requires Rust/Cargo, a C/C++
toolchain, CMake/Ninja, Git, Python 3, pkg-config, Node.js and pnpm, together with
Servo's graphics and font development dependencies, including Wayland/EGL,
OpenGL, fontconfig and FreeType. Linux packaging also requires `patchelf`.
Bun is needed only for apps that use a Bun backend.

```sh
git clone https://github.com/Hunter2030ZeRo/Weber.git
cd Weber
bash scripts/bootstrap.sh
bash scripts/run.sh
```

Bootstrap fetches the pinned Servo source, applies Weber's patches, installs the
UI dependencies and builds the JIT host. The first build compiles a browser
engine and takes time. The launcher opens an embedded interaction demo without
a development server.

### 2. Create an application

From the Weber checkout, create a Workbench app in a sibling directory:

```sh
node sdk/cli.mjs init ../weber-notes workbench
cd ../weber-notes
npm install
npm run dev
```

This opens the app in a native Weber window connected to Vite. Edit
`src/main.tsx` or its stylesheet to see updates through HMR. Stop development
before running the next commands:

```sh
npm run check
npm run build
npm start
```

| Command | Result |
| --- | --- |
| `npm run dev` | Vite development server and a native app window |
| `npm run check` | TypeScript validation |
| `npm run build` | Compiled JavaScript, CSS and app manifest in `dist/` |
| `npm start` | Run the compiled app with the native host |
| `npm run package` | Bundle the compiled app and a prepared native runtime in `package/` |

Templates: [`solid`](examples/solid) · [`dom`](examples/dom) ·
[`react`](examples/react) · [`vue`](examples/vue) ·
[`svelte`](examples/svelte) · [`angular`](examples/angular) ·
[`notes`](examples/notes) · [`node`](examples/node) · [`native`](examples/native) · [`windows`](examples/windows).
[`workbench`](examples/workbench) combines documents, window controls and system integration.
React and Vue use their standard DOM renderers and official Vite plugins. The SDK
does not install Solid in DOM/React/Vue/Svelte/Angular projects. Svelte uses its
official Vite plugin; Angular uses the Analog Vite plugin and strict Angular
template compilation. See [framework integration](docs/frontend-frameworks.md)
for tested versions, lifecycle integration and limits.
The `windows` template demonstrates multiple app windows on the current host.
Use `weber init PROJECT native` for the Rust counter or add `--backend native`
to a UI template. The native backend uses the same bounded pipe protocol as Bun
and Vulcan. See the [native backend guide](docs/native-backend.md).

### 3. Package for distribution

Build a release host and prepare its private libraries from the Weber checkout,
then package the app. The following continues from `weber-notes` above:

```sh
cd ../Weber
cargo build --release --locked
python3 scripts/package.py --profile release --output target/package/weber
export WEBER_HOST="$(pwd)/target/package/weber/weber"

cd ../weber-notes
npm run package
./package/app-dev.weber.workbench
```

For a WebGL2-enabled host, build with `cargo build --release --locked --features webgl2`
before packaging. The compositor and graphics driver must support the required
OpenGL ES features.

The bundle contains the native executable, private libraries, notices and app
resources. A JIT app without a backend runs without Node.js, npm or Bun installed.
The app executable resolves its resources beside itself, so it works from a
different working directory or after moving the whole package. Its default name
is `app-<app-id>`, with an override through
`weber package dist package --executable-name my-app`.
The package also provides `./package/weber --app ./package/application` for
explicit launches. A standalone host can open a dashboard with
`weber https://dashboard.example`.
Packaging also generates `<app-id>.desktop`; after moving the bundle, regenerate
it with `weber launcher /absolute/bundle /output/app.desktop` before installing
it in your desktop application directory. Weber does not install it automatically.
A compatible system glibc loader, Wayland compositor, GPU/EGL drivers and fonts
are still required; this is not a universal Linux binary.

The SDK can also be installed independently of the source checkout using local
tarballs. See the [npm distribution guide](docs/npm-distribution.md) for creating
and installing the SDK and platform runtime packages.

## Build on Windows x64

Use the MSVC Rust target and the [Servo Windows build prerequisites](https://book.servo.org/building/windows.html).
The Weber build also needs Python, Git Bash, Node.js and pnpm. Prepare the pinned
source from Git Bash (`bash scripts/bootstrap.sh --prepare-only`). From a Visual
Studio x64 developer PowerShell, build the SpiderMonkey host and package it:

```powershell
cargo build --locked --release --features webgl2
python scripts/package.py --output target/package/weber
./target/package/weber/weber.exe --app C:/Path/To/CompiledApp
./target/package/weber/weber.exe https://example.com
```

The system needs a WGL/OpenGL-capable display driver and the Visual C++ x64
Redistributable. Use `WEBER_HOST` with the prepared `weber.exe` and
`node sdk/cli.mjs package dist package --executable-name MyApp` to produce
`MyApp.exe`. The package supports relocation with its application directory
and DLLs beside the runtime. The Windows preview uses Win32 clipboard, Common
Item Dialog and backend Job Objects. Native notifications, surrounding-text
exchange and the Hermes build are outside this preview.

## Build on macOS

Use Rust, Python, Node.js, pnpm, and the [Servo macOS prerequisites](https://book.servo.org/building/macos.html).
The preview runs on macOS 13 and later. Build binaries for the architecture of
the target Mac, then prepare the runtime:

```sh
bash scripts/bootstrap.sh --prepare-only
cargo build --locked --release --features webgl2
python3 scripts/package.py --output target/package/weber
./target/package/weber/weber --app /path/to/compiled-app
./target/package/weber/weber https://example.com
```

Set `WEBER_HOST` to the prepared runtime and run
`node sdk/cli.mjs package dist MyApp.app --executable-name MyApp` for a Finder
application. Its `Contents/MacOS/weber` also accepts CLI arguments. The bundle
contains application files under `Contents/Resources/application`.
The preview uses AppKit file sheets and the macOS pasteboard with the shared
Servo rendering path. Native notifications, extended IME surrounding text, and
Hermes AOT are outside this preview. The development bundle is not notarized.

## Runtime choices

| Runtime | Role | Status |
| --- | --- | --- |
| **SpiderMonkey** | JavaScript execution and Servo DOM integration | Default JIT path; the normal host excludes Hermes |
| **Bun** | Optional backend for Node.js-oriented code | Separate app-owned process; compatibility depends on the APIs and packages used |
| **Static Hermes** | Native AOT compilation of app logic | Experimental, opt-in source toolchain; further integration is deferred |

The current Hermes path still uses a SpiderMonkey adapter to reach Servo's DOM.
It does **not** replace Servo's JavaScript engine or provide a Hermes-only DOM.
Existing measurements have not demonstrated a startup and memory advantage over
the JIT host. See the [AOT performance gate](docs/beta-plan.md#aot-product-gate)
and [measured comparison](docs/beta-foundation-validation.md).

## Validation

The [0.6 developer alpha](docs/linux-alpha-06.md) adds a runnable Workbench and
application/window/system acceptance gates. See its exact scope and reproduction
steps before using Weber as a downstream desktop UI foundation.

[0.6.0-alpha.3 native editing](docs/native-editing-alpha3.md) adds bounded
Wayland surrounding text, Hanja replacement, painted-caret candidate positioning
and native basic `contenteditable` editing with undo/redo. Tests use real Fcitx5
and OS input in isolated **Hyprland 0.56.2** and GNOME sessions. Ordinary HTML
controls use these paths automatically. Physical keyboards, full rich-editor
conformance and a complete downstream desktop remain separate validation.

The [shell foundation](docs/shell-foundation.md) adds an optional clickable
layer-shell panel, bounded Hyprland IPC and a separate IME-capable window picker.
Its native acceptance covers one private Hyprland output at scale 1; it is an
initial prototype foundation, not a complete desktop environment.

**Simulacrum uses Hyprland as its compositor.** Weber supplies application UI and
system integration; it does not implement a replacement compositor. The same
framework remains intended for ordinary applications and future Windows/macOS
hosts.
The local npm workflow has been exercised outside the source checkout, including
installation, type checking, builds, packaging and relocation. Native tests ran
the Notes app in isolated GNOME Wayland windows and checked programmatic input,
Save/Reload, a second window, persistence across restart and Vite HMR. These tests
do not establish physical keyboard/IME behavior, Windows/macOS support or
clean-machine compatibility.

The recorded compatibility milestone covers **1,474 selected WPT subtests** from
17 locked upstream files and 15 application scenarios. The
[profile report](docs/profile-validation.md) identifies the tested engines and
builds; it is not a whole-browser conformance score.

Performance results include their workload and build identity. Current work
targets idle activity, small-DOM scheduling and window lifetime; no blanket
memory or startup advantage over Electron or native GUI frameworks is claimed.

## Documentation

**[한국어 개발자 문서](docs/guide/ko/index.md) · [English developer guide](docs/guide/en/index.md)**

Start with a working app, browse the [SDK reference](docs/guide/en/api.md), or follow a request through the [runtime](docs/guide/en/architecture.md). The [documentation site](docs/guide/README.md) supports offline search and section-by-section language switching.

| Topic | Guide |
| --- | --- |
| UI libraries | [Plain DOM, Solid, React, Vue, Svelte and Angular](docs/frontend-frameworks.md) |
| Build tools and SDK | [Vite workflow](docs/vite-workflow.md) · [Local npm distribution](docs/npm-distribution.md) |
| Native windows | [Runtime and ownership](docs/native-runtime.md) · [Window controls and validation](docs/platform-validation.md) |
| Persistent data | [Storage API and Notes example](docs/app-storage.md) |
| Clipboard | [Native text clipboard API and validation](docs/clipboard.md) |
| Files and lifecycle | [Text files, close decisions and diagnostics](docs/files-and-lifecycle.md) |
| Korean IME | [Implementation and real-engine acceptance](docs/korean-ime.md) |
| Linux alpha | [Workbench, system APIs and acceptance](docs/linux-alpha-06.md) |
| Linux preview | [Document and lifecycle foundation](docs/linux-foundation-05.md) · [Initial acceptance](docs/linux-preview-milestone.md) |
| Optional backend | [Bun integration](docs/bun-backend.md) · [Backend validation](docs/bun-backend-validation.md) |
| Web compatibility | [Locked test profile](docs/compatibility-target.md) · [Profile validation](docs/profile-validation.md) |
| Large application ports | [Renderer/workspace/extension-host gaps and acceptance plan](docs/large-app-porting.md) |
| Text geometry and browser storage | [Implementation, native results and remaining failure](docs/range-storage-validation.md) |
| Actual Monaco and wrapping | [Pinned editor, native Hangul/worker tests and reproduction](docs/monaco-wrapping-validation.md) |
| Monaco resources | [Actual resource measurements and Worker termination fix](docs/monaco-resources.md) |
| Worker memory reclamation | [Same-binary teardown memory comparison and policy](docs/worker-memory-reclamation.md) |
| Process and data transport | [Direct calls, shared memory/file mappings and control pipes](docs/transport-policy.md) |
| Window activation | [Wayland tokens, focus and lifetime checks](docs/window-activation.md) |
| Performance | [Servo 0.8 query optimization](docs/offset-query-optimization.md) · [Executable residency](docs/executable-residency.md) · [Font lifetimes](docs/font-lifetime-optimization.md) · [Window resource lifetimes](docs/window-resource-optimization.md) · [Document transfers](docs/native-transfer-optimization.md) · [General CPU](docs/jit-cpu-analysis.md) · [Input CPU](docs/editing-cpu-analysis.md) |
| Shell foundation | [Optional layer panel, Hyprland IPC and native window picker](docs/shell-foundation.md) |
| Project direction | [Linux beta checklist](docs/linux-beta-checklist.md) · [Beta plan](docs/beta-plan.md) · [Architecture](docs/architecture.md) |

Builds pin Servo to `4e136d8ef31b7c4748fbfac606ca463f3efd7537` (v0.8.0).
Migration evidence and validation scope are recorded in [Servo 0.8 migration](docs/servo-0.8-migration.md).
`Cargo.lock` and `app/pnpm-lock.yaml` pin resolved native and UI dependencies;
tracked patches document Weber's engine extensions. Generated files, engine
checkouts, local test artifacts and compiled packages are excluded from Git.

Linux layer-shell 패널의 기본 상단 배치와 왼쪽 배치는 [패널 배치 문서](docs/layer-panel-edges.md)에 설명했습니다.
