# Hyprland and panels

To display workspaces or windows on Hyprland, use `createHyprlandClient` in a Bun backend. Check connectivity in a normal window first. Use a panel when the UI needs to reserve an edge of the screen.

## Connect a backend

Define these two methods in a [Bun backend](bun.md). The `@weber/sdk/hyprland` module uses `node:net`, so importing it into a UI bundle fails the build.

```js
import { createHyprlandClient } from "@weber/sdk/hyprland";

const client = createHyprlandClient();
export default {
  desktop: (_, { signal }) => client.snapshot({ signal }),
  changes: (_, { signal, emit }) => client.watch(emit, { signal })
};
```

`createHyprlandClient(options?: HyprlandOptions)` returns an object with the methods below. Construction checks the options. The methods establish actual connections.

| Option | Default | Constraint |
| --- | --- | --- |
| `runtimeDir` | `XDG_RUNTIME_DIR` | Absolute Linux path |
| `instance` | `HYPRLAND_INSTANCE_SIGNATURE` | 1–200 ASCII letters, digits, underscores, dots or hyphens |
| `timeoutMs` | 2,000 | Finite duration from 10 to 10,000 milliseconds |

## Query, watch and focus

- `snapshot({ signal }?) → Promise<HyprlandSnapshot>` — Queries monitors, workspaces, clients and the active window in parallel. A read failure rejects the promise. The four replies can reflect slightly different moments.
- `watch(emit, { signal }) → Promise<void>` — Delivers a full snapshot on connection and after events. The `emit` callback may be synchronous or asynchronous. Abort the required `AbortSignal` to stop watching.
- `focusWorkspace(id, { signal }?) → Promise<boolean>` — Takes an integer from 1 through 2,147,483,647.
- `focusWindow(address, { signal }?) → Promise<boolean>` — Takes `0x` followed by 1–16 hexadecimal digits. Both focus methods throw `TypeError` synchronously for invalid arguments. They resolve to `true` on acknowledgment. Confirm the change in a new snapshot.

The UI starts a subscription in `mount` and returns the unsubscribe function. This uses the `changes` method registered above.

```ts
import { defineApp } from "@weber/runtime";
import { subscribe } from "@weber/sdk/backend";

defineApp({
  mount(root) {
    return subscribe<{ connected: boolean; activeAddress: string }>(
      "changes", null,
      state => {
        root.textContent = state.connected
          ? state.activeAddress || "No active window"
          : "Reconnecting…";
      },
      { onError: error => { root.textContent = error.message; } }
    );
  }
});
```

## Snapshot fields and limits

`HyprlandSnapshot` includes `connected: boolean`, `error: string | null`, `truncated: boolean`, `activeAddress: string` and the following arrays. An unavailable active address is an empty string.

| Array | Fields | Maximum |
| --- | --- | --- |
| `monitors` | `id: number`, `name: string`, `activeWorkspace: number`, `focused: boolean` | 8 |
| `workspaces` | `id: number`, `name: string`, `monitor: string`, `windows: number` | 32 |
| `clients` | `address: string`, `title: string`, `class: string`, `workspace: number`, `pid: number` | 48 |

Names, titles and similar strings are clipped at 200 UTF-16 code units. If JSON exceeds 24 KiB, clients are removed from the end. Count or size reductions set `truncated`. Each client permits 16 simultaneous command requests and up to 1 MiB per response.

The watcher batches events for about 60 ms before refreshing. A disconnect emits `connected: false` with empty arrays and an error message. Retry delays grow from 100 ms up to three seconds. Avoid sending focus requests using an old list while disconnected.

## Run a panel

Start at the checkout root after [Quick start](index.md). This requires Bun and a Linux Wayland compositor with layer-shell support. Keep the `shell` template’s own backend intact when trying these commands.

```bash
cargo build --locked --features layer-shell
export WEBER_HOST="$PWD/target/debug/weber-servo"
node sdk/cli.mjs init ../weber-panel shell
cd ../weber-panel
npm install
npm run build
WEBER_PANEL_EDGE=left ./node_modules/.bin/weber panel dist
```

`WEBER_PANEL_EDGE` defaults to `top` and reserves 48 units of height. `left` reserves 64 units of width. Panels require JIT-only apps and never request keyboard focus. They support calls to the app backend. Ordinary native APIs such as window management require a regular window. Use a separate regular window for search and IME input.

See `sdk/hyprland.mjs`, `sdk/hyprland.d.mts` and `src/platform/linux/layer.rs`.
