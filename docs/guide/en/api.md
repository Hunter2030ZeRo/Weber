# API overview

Find the module for your task, then open its reference for call signatures, return values, failure cases and examples.

## APIs for the UI

| Task | Import path | Key APIs |
| --- | --- | --- |
| Register and dispose of an app | [@weber/runtime](runtime.md) | `defineApp`, `ApplicationOptions` |
| Render a Solid component | [@weber/solid](runtime.md) | `defineSolidApp` |
| Create windows, observe state and defer closing | [@weber/sdk/window](window.md) | `openWindow`, `onWindowsChanged`, `onCloseRequested` |
| Persist preferences and data by app | [@weber/sdk/storage](storage.md) | `getValue`, `setValue`, `listKeys` |
| Copy system clipboard text | [@weber/sdk/clipboard](clipboard.md) | `readText`, `writeText` |
| Open and save user-selected UTF-8 files | [@weber/sdk/files](files.md) | `openTextFile`, `saveTextFile` |
| Inspect displays, send notifications and open links | [@weber/sdk/system](system.md) | `getSystemInfo`, `showNotification`, `openExternal` |
| Call backend methods, subscribe and receive bytes | [@weber/sdk/backend](backend.md) | `invoke`, `subscribe`, `invokeBlob` |

For example, call the following from `mount` in a regular Weber window to read its title and an app preference.

```ts
import { currentWindow } from "@weber/sdk/window";
import { getValue } from "@weber/sdk/storage";

async function inspect() {
  const { id, title } = currentWindow();
  const theme = await getValue("theme");
  return { id, title, theme: theme ?? "system" };
}

void inspect().then(console.log).catch(console.error);
```

`currentWindow` returns a snapshot immediately. `getValue` reads from disk so you await it. Putting both inside an `async` function allows one `catch` to handle failures from either step.

## Tooling and backend APIs

| Where it runs | Module | Purpose |
| --- | --- | --- |
| Project generator | [@weber/sdk/init](cli.md) | Scaffold a template with `initFromArgs` and `initArguments` |
| Vite configuration | [@weber/sdk/vite](frameworks.md) | Register aliases and transforms with `weber()` |
| Development HTML | [@weber/sdk/dev](frameworks.md) | Call `mount()` after the entry loads |
| Linux backend | [@weber/sdk/hyprland](hyprland.md) | Watch workspaces with `createHyprlandClient` |

## Package names and aliases

The examples assume a project created by `weber init`. The name in `sdk/package.json` is `@hunter2030zero/weber-sdk`. The generator installs the checkout path or an npm alias under the development dependency key `@weber/sdk`.

Generated projects use `@weber/runtime` and `@weber/solid` as short names for the SDK’s `./runtime` and `./solid` entries. Keep the generated `vite.config.mjs` and `tsconfig.json` in sync. Import one of the subpaths in the tables instead of the package root.

## Reading a result

- **Immediate return** — Read a value the host already knows. A request to resize can return before the size changes.
- **Promise** — Completion depends on the API. For example, a newly created window may still be waiting for its first frame.
- **Cleanup function** — Save the function when you subscribe. Call it when the view goes away.
- **Cancellation** — Canceling a file picker returns `null`. For cancellation via `AbortSignal`, check the error path.

Search by function name with **Ctrl K** or **⌘ K**. See [Runtime architecture](architecture.md) to understand where DOM and Weber-specific calls run.
