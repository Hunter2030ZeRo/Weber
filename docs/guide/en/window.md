# Windows and lifecycle

Use `@weber/sdk/window` to open a second view of the same app, observe native window state, and give users a chance to save before closing.

## Open a second window

Call `openWindow(options?: WindowOptions)` from a user action. Every new window runs the same entry point, so opening a window unconditionally during startup creates more windows until the limit is reached.

Try this in `src/main.ts` of [Your first app](first-app.md).

```ts
import { defineApp } from '@weber/runtime';
import { openWindow, setWindowTitle } from '@weber/sdk/window';

defineApp({
  mount(root) {
    const button = document.createElement('button');
    button.textContent = 'New window';
    button.onclick = async () => {
      button.disabled = true;
      try {
        const win = await openWindow({ width: 720, height: 480 });
        setWindowTitle('Notes #' + win.id, win.id);
      } catch (error) {
        console.error('Could not open window', error);
      } finally {
        button.disabled = false;
      }
    };
    root.append(button);
  }
});
```

All `WindowOptions` fields are optional. The host rejects unknown fields.

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `title` | `string` | `"Weber"` | Initial title, up to 1,024 UTF-8 bytes. A page title change can replace it. |
| `width`, `height` | `number` | `960`, `720` | Requested inner size in logical pixels. Each must be an integer from 64 to 8,192. |
| `decorations` | `boolean` | `true` | Ask the desktop to draw the frame and title bar. |
| `resizable` | `boolean` | `true` | Allow interactive resizing. |

The returned `Promise<WindowInfo>` resolves when the native window is `ready`. The page may still be loading and the compositor decides which window gets focus. The SDK checks roughly every 16 ms and requests a close on a 5-second timeout. Creation failures reject the promise. Wait for the new window before closing the opener.

## Read window state

`currentWindow(): WindowInfo` returns the calling window. `listWindows(): WindowInfo[]` includes opening and ready windows in this app, excluding failed ones. Both read synchronously. Keep IDs only for the current run.

| `WindowInfo` | Type and interpretation |
| --- | --- |
| `id`, `state` | Positive numeric ID and one of `opening`, `ready`, `failed`. All other fields are optional. |
| `title`, `error` | Strings. A failed creation can carry a diagnostic in `error`. |
| `width`, `height`, `scaleFactor` | Numbers. Divide **physical** inner dimensions by the scale factor to estimate logical dimensions. |
| `focused`, `maximized`, `fullscreen`, `resizable`, `decorations` | Boolean flags reported by the desktop. |
| `minimized`, `theme`, `display` | Boolean, `dark` or `light`, and [DisplayInfo](system.md), respectively. Each may be `null` when unknown. |

## Change a window

These commands return `void` after queuing a request. Omit `id: number` to target the current window. The desktop can constrain or ignore a request, so update controls from the next snapshot.

| Call | Effect |
| --- | --- |
| `setWindowTitle(title: string, id?)` | Change the native title. The creation limit also applies here. |
| `resizeWindow(width: number, height: number, id?)` | Request a new inner size using the same logical units and limits as creation. |
| `setWindowMaximized(value: boolean, id?)` | Maximize or leave maximized mode. |
| `setWindowFullscreen(value: boolean, id?)` | Enter or leave borderless window fullscreen. DOM element fullscreen is independent. |
| `setWindowResizable(value: boolean, id?)` | Enable or disable interactive resizing. |
| `setWindowDecorations(value: boolean, id?)` | Request or remove native decorations. |
| `minimizeWindow(id?)` | Request minimization. Wayland offers no corresponding restore command or reliable minimized-state query here. |
| `requestWindowAttention(id?)` | Ask the desktop to draw attention to the window. Focus may stay elsewhere. |
| `closeWindow(id?)` | Request a close, subject to the target window’s handler. The app exits when its last running window closes. |

### Custom title bars and resize handles

`beginWindowDrag(): void` and `beginWindowResize(direction: ResizeDirection): void` operate on the focused calling window. Call them immediately on a real left-button press. At `click` time the button is already up.

```ts
import { beginWindowDrag, beginWindowResize } from '@weber/sdk/window';

document.querySelector<HTMLElement>('#titlebar')?.addEventListener('pointerdown', event => {
  if (event.button === 0) beginWindowDrag();
});
document.querySelector<HTMLElement>('#corner')?.addEventListener('pointerdown', event => {
  if (event.button === 0) beginWindowResize('south-east');
});
```

`ResizeDirection` accepts `north`, `south`, `east`, `west`, `north-east`, `north-west`, `south-east` or `south-west`. Give the drag area and resize handle separate hit targets.

## Subscribe to changes

`onWindowsChanged(listener: (snapshot: WindowSnapshot) => void): () => void` sends an initial read-only snapshot and coalesces subsequent changes. It can skip intermediate sizes and short-lived windows. Each snapshot contains a numeric `revision`, the `windows` array and [system information](system.md) in `system`.

```ts
import { currentWindow, onWindowsChanged } from '@weber/sdk/window';

const id = currentWindow().id;
const stop = onWindowsChanged(({ windows }) => {
  const here = windows.find(win => win.id === id);
  document.body.classList.toggle('inactive', here?.focused === false);
});
window.addEventListener('pagehide', stop, { once: true });
```

Call the returned function when disposing a component. The SDK shares a limit of 64 listeners in the calling document with `onSystemChanged`. Native watches end on close or navigation.

## Save before closing

`onCloseRequested(handler: () => boolean | Promise<boolean>): () => void` intercepts both desktop and SDK close requests. Only an explicit `true` allows closing. Returning `false`, throwing, or rejecting keeps the window open. A single pending decision covers repeated requests.

```ts
import { onCloseRequested } from '@weber/sdk/window';
import { saveTextFile } from '@weber/sdk/files';

const editor = document.createElement('textarea');
document.body.append(editor);
let dirty = false;
editor.oninput = () => { dirty = true; };

const release = onCloseRequested(async () => {
  if (!dirty) return true;
  const draft = editor.value;
  try {
    const saved = await saveTextFile(draft, 'draft.txt');
    return saved !== null && editor.value === draft;
  } catch (error) {
    console.error('Save failed', error);
    return false;
  }
});
window.addEventListener('pagehide', release, { once: true });
```

For a complete app, see [Saving before close](editor.md). Register one handler per window and call the returned function to remove it. The example also keeps the window open if the content changed during the save. The [file chooser](files.md) requires focus, so a background close may need an in-app prompt to bring the user back.

## Errors and low-level access

- A maximum of 16 windows can be opening or ready in a host. A burst of commands can fill the 64-entry native queue. Synchronous calls can throw `NativeError` for a stale ID, invalid parameters or a full queue.
- `nativeRequest(value: Record<string, unknown>): any` is the synchronous bridge used by SDK modules. For example, `{ op: 'info' }` is the request behind `currentWindow()`. Prefer the typed wrappers. An ordinary browser tab lacks the Weber bridge and can raise `Native window API unavailable`.

Source files are `sdk/window.ts`, `src/native.rs` and `src/host.rs`.
