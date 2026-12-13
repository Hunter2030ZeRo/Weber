# Troubleshooting

Find the first step that fails. A TypeScript error, a window that never opens and an exception inside a running window each have a different place to start.

## Isolate the failing step

Run these commands one at a time in a [generated app](first-app.md). Stop on the first failure. Close the development window before starting the build.

```bash
npm run check
npm run dev
npm run build
npm start
```

| First failure | Check first |
| --- | --- |
| `check` | The first compiler diagnostic, installed dependencies and framework-specific config. See [frontend frameworks](frameworks.md). |
| `dev` | The host chosen by the SDK, backend compilation and the Vite startup log. The terminal prints `Weber development (SpiderMonkey)` when the server is ready to launch the host. |
| `build` | The project entry, Vite output options, backend inputs and output directory. Build checks types again. |
| `start` | `npm start` reads the existing `dist/app.json`. Build again after editing source, then compare with development mode. |

## No native window appears

On Linux run the app from a terminal in your Wayland desktop session. Check the shell that launches Weber. An SSH shell, container or X11-only session may not have access to the compositor.

```bash
printf 'Wayland=%s\nHost=%s\n' "$WAYLAND_DISPLAY" "$WEBER_HOST"
./node_modules/.bin/weber --help
if [ -n "$WEBER_HOST" ]; then "$WEBER_HOST" --build-info; fi
```

An empty `WEBER_HOST` is normal when using automatic discovery. When set, it takes priority. It must point to an executable. Compare `sdkWorkflowVersion`, `targetOs`, `targetArch` and the relevant protocol fields against the [runtime requirements](distribution.md). For the [source build](index.md), run `bash scripts/run.sh --build-info` from the Weber checkout to inspect the debug binary.

- **`Could not install`** — Check whether your npm registry contains the exact platform package and SDK version printed in the error. A prepared local host can be selected with `WEBER_HOST`.
- **`Invalid Weber runtime cache`** — Weber found an entry that failed verification. Preserve it for inspection and try a fresh cache root with `WEBER_CACHE_DIR="$(mktemp -d)" npm run dev`. This can download a new copy when no local host takes precedence.
- **`Servo revision mismatch`** — From the checkout, compare `git -C vendor/servo rev-parse HEAD` with the revision in `scripts/bootstrap.sh`. Preserve local engine changes and prepare a clean checkout of the matching Weber revision.

## Blank window or Application error

Weber loads `sdk/diagnostics.mjs` before the entry script in development and in compiled apps. It displays uncaught errors, failed resources and unhandled promise rejections in an **Application error** overlay. Copy the message and the first stack frame that belongs to your app before trying another action. The panel reuses the latest message and limits its length.

**Dismiss** removes the panel. The failed operation is still your app's responsibility. **Close window** requests a native close, so an [unsaved-changes handler](editor.md) can keep the window open.

| Message or symptom | Next action |
| --- | --- |
| `Weber application entry did not define an app` | Ensure the development HTML contains `id="aot-dom-root"` and imports the entry before calling `mount()`. The entry must register [defineApp](runtime.md) synchronously. |
| `Unable to load …` | Note the failing URL. If it only fails after a build, compare its path and case with the keys in `dist/app.json` under `assets`. |
| `Node.js runtime API … is not available in Weber UI code` | Inspect direct and transitive imports. Use [file dialogs](files.md) for user-selected text files or move Node-dependent code to a [Bun backend](bun.md). |
| A button fires twice after a reload | Remove listeners, timers and subscriptions in the cleanup function returned by `mount(root)`. Check the [remount test](testing.md). |

## Native calls fail or appear to do nothing

- **`Native window API unavailable`** — Use the native window opened by `npm run dev`. A tab visiting the Vite URL lacks the Weber host bridge.
- **Focus errors** — Start [clipboard](clipboard.md), [file](files.md) and [external URL](system.md) requests from a focused window. Check `currentWindow().focused` when the user invokes the command. A newly created window can be ready before receiving focus.
- **`This application has no backend connection`** — Verify `weber.json` declares the backend and restart the development session after backend changes. The SDK builds the backend before starting Vite. Check [backend calls](backend.md) and [native executables](native.md).
- **Missing saved values** — Compare the app ID, area and `getAppPaths()` in both runs. A new ID opens a different [store](storage.md).
- **`Application file hash mismatch`** — Rebuild from source into a dedicated output directory, then regenerate the package. Keep generated files and the manifest from the same build together.

## Record a reproducible failure

In the app directory, build first. Use a fresh file to keep events from earlier runs separate. Reproduce the issue, close the window and inspect the last events.

```bash
npm run build
log="$(mktemp)"
WEBER_TELEMETRY="$log" npm start
printf 'Log: %s\n' "$log"
tail -n 20 "$log"
```

The host appends one JSON object per line. Follow `data.stage`, `data.windowId` when present, and `hostElapsedMs`. Look for `application-error` near the failure. The overlay can still appear if the host cannot record that event. Include the exact command, SDK and host versions, OS, compositor, expected result, observed result and a minimal example. Review messages for private data before sharing logs.

See `sdk/diagnostics.mjs`, `sdk/dev.mjs`, `sdk/runtime-install.mjs`, `src/main.rs` and `src/telemetry.rs`.
