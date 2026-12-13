# Runtime architecture

When you click the button in [Your first app](first-app.md), which code saves the count and which code draws the next frame? Follow a window from startup to shutdown to see where the UI, Rust host and optional backend fit.

## Where code runs

| Component | Responsibility | Lifetime and sharing |
| --- | --- | --- |
| CLI and Vite | Development server, type checks and bundling | Used during development and builds. Packages run without a Vite server. |
| Rust host | Event loop, windows, OS services and backend connection | Manages the windows of one running app instance. |
| Servo and WebView | Web documents, JavaScript, layout and painting | Regular windows share one Servo instance. Each has its own WebView, document and rendering context. |
| Storage worker thread | Read and write app-scoped JSON | Created on demand. Windows in the host share its queue. |
| Application backend | App-defined methods and events | When configured, the host starts one child process shared by the windows of this instance. |

Treat each window's globals and component state as local. Keep the selected tab in the UI, persist preferences across restarts with [storage](storage.md), and put a work queue shared by multiple windows in the [backend](backend.md).

## From launch to the first window

1. **Select the entry.** `weber dev` passes a local Vite URL to the host. `weber run dist` passes the compiled directory via `--app`. With no arguments, a packaged application executable checks its name in `manifest.json` to locate the app.
2. **Prepare the app.** For a compiled app, the host validates the [manifest and files](config.md) and selects `weber-app://<host>/web.html` using a hostname derived from the app ID. Host-generated HTML loads registered CSS, `web.js`, diagnostics and bootstrap code. If configured, the backend process starts before window creation.
3. **Create the window.** For regular windows, `App::resumed` initializes Servo and the `weber-app` protocol. `Running::create` connects a winit window, a rendering context, a bridge and a WebView. The initial window has ID `1`.
4. **Mount the UI.** The entry module registers the application with [`defineApp`](runtime.md). [`@weber/sdk/dev`](frameworks.md) mounts it into `#aot-dom-root` in development. The compiled web app uses `src/application_bootstrap.js`.

[`openWindow()`](window.md) opens the same app URL in a new window. Its promise resolves on native creation. The first visible frame and keyboard focus are separate events.

## From a click to a saved value

Trace `await setValue("clicks", count + 1)` from the first app. This path works without Bun or an application backend.

```text
UI  →  sdk/storage.ts  →  sdk/window.ts
                              ↓
                    Delegate::host_exchange
                              ↓
                    native::exchange_value
                              ↓
                    storage::submit  →  WeberStorage
                                             ↓
UI  ←  Promise  ←  storage.poll  ←  queued reply
```

1. winit delivers pointer input. `src/input.rs` forwards events to the target WebView. The document's click handler temporarily disables the button and calls `setValue`.
2. `sdk/storage.ts` checks the JSON value and size, then creates a `storage.start` request. The common transport in `sdk/window.ts` passes it to the host.
3. The host checks the calling document and request, then queues the operation via `storage::submit`. The returned ID acknowledges submission. A thread named `WeberStorage` processes writes in order.
4. While requests remain, the SDK schedules a `storage.poll` check after roughly 8 ms and reschedules as needed. A successful reply resolves the promise and the example advances the count. On failure the example keeps the previous count and shows the error.

Completion depends on the operation. `currentWindow()` synchronously reads a host snapshot. Window mutations run when the event loop drains the command queue. The host can coalesce intermediate window updates, so render from the latest subscription snapshot.

[Backend calls](backend.md) follow a different route. The host forwards work to the child process and associates replies with request IDs. Subscription events wake the host and reach the subscribing window's document. See the [IPC specification](ipc.md) for the message format.

## Navigation and shutdown

The bridge carries requests between the web document and the host. SDK calls in a regular window belong to the top-level document at its launch origin, identified by the URL scheme, host and port. Opening the development URL in a standalone browser does not provide the native APIs.

A same-document history change preserves the binding. When the window switches documents, the host clears the old document's backend, storage, clipboard, file and system request state and detaches window subscriptions. Subscribe again in the new document. An issued write may still finish, so reread saved state after reload.

Use [`onCloseRequested`](window.md) to handle window close requests. If a save must finish first, await it in that callback before returning `true`. Closing the last regular window exits the event loop and releases shared resources.

## When a frame appears

When Servo signals a new frame, `notify_new_frame_ready` requests a redraw. On `RedrawRequested`, the host activates that window's rendering context and calls `WebView::paint`, `pre_present_notify` and `present` in sequence. A DOM change, a completed write and a presented frame are separate milestones.

The regular winit loop uses `Wait` when no pending activation request needs a deadline. Servo and native commands can wake it. Schedule animations through your [framework](frameworks.md) or `requestAnimationFrame`.

## Execution modes and platform boundaries

| Path | Scope |
| --- | --- |
| SpiderMonkey JIT | Default development and build path. Servo runs the web bundle. |
| Static Hermes AOT | Experimental Linux path for application logic. Requires a compatible `app.so` and host. Servo continues to own the document and rendering, with an adapter for DOM operations. |
| Wayland panel | Requires a Linux `layer-shell` host, JIT-only app and compatible compositor. The panel can use its application backend and never requests keyboard focus. Use a regular window for native window APIs or text input. |

`--backend native` attaches a separate executable. It is independent of UI compilation, so a JIT app can use a [native backend](native.md). See [Hyprland](hyprland.md) for the panel and regular window workflow.

## Where to find the implementation

| Behavior to change | Start here |
| --- | --- |
| App selection and asset loading | `src/main.rs`, `src/assets.rs`, `src/application_bootstrap.js` |
| Windows, input and painting | `App`, `Running` and `Delegate` in `src/host.rs`, plus `src/input.rs` |
| Document replacement and native commands | `src/bridge.rs`, `src/native.rs`, `sdk/window.ts` |
| Storage and OS services | `src/storage.rs`, `src/platform/mod.rs` and its OS-specific subdirectories |
| Backend and IPC | `sdk/backend.ts`, `src/backend.rs`, `crates/weber-ipc/` |
| AOT and panels | `src/aot.rs`, `src/dom.rs`, `src/dom_adapter.js`, `src/platform/linux/layer.rs` |
