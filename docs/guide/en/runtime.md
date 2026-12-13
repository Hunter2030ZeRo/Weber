# App lifecycle

`defineApp` registers the UI for a window. Weber calls `mount` to display it and cleans up the previous view before mounting the same app again.

## defineApp(options)

Import it from `@weber/runtime`. It accepts one `ApplicationOptions` object and returns the registered app synchronously.

```ts
import { defineApp, type ApplicationOptions } from "@weber/runtime";

const options: ApplicationOptions = {
  title: "Hello",
  mount(root) {
    const output = document.createElement("output");
    output.id = "greeting";
    output.textContent = "Hello, Weber";
    root.append(output);
    return () => output.remove();
  },
  test() {
    const text = document.getElementById("greeting")?.textContent;
    if (text !== "Hello, Weber") throw new Error("Missing greeting");
    return { passed: true, text };
  }
};

export const app = defineApp(options);
```

| Property | Required | Behavior |
| --- | --- | --- |
| `mount(root: HTMLElement)` | Yes | Create the UI synchronously and return `void` or a cleanup function with no arguments. |
| `title: string` | No | A nonempty string sets `document.title` immediately before each mount callback. |
| `test(): Record<string, unknown>` | No | Return a result object synchronously when tested. Throw to report failure. |

Registration throws `TypeError` if `mount` is not a function. On success it assigns the object to `globalThis.WeberUserApp`. Register once per entry. Another definition replaces the global reference without running the previous app’s cleanup.

## Returned app object

- `app.mount(root): void` — Unmounts the current view first. A missing root or a `nodeType` other than 1 throws `TypeError`. Even an invalid remount therefore removes the previous view.
- `app.unmount(): void` — Runs cleanup, then clears all children of the root in a `finally` block. A cleanup exception propagates to the caller. Use a dedicated root.
- `app.test(): Record<string, unknown>` — Calls the registered `test`. Calling it without a test throws `This application has no test entry`. See [Testing](testing.md).

The [generated HTML and mount()](frameworks.md) handle mounting during development. The built app uses `src/application_bootstrap.js`. You can leave the call out of the application entry.

## Cleaning up async work

An `async mount` returns a promise, so the runtime cannot register a cleanup function from it. Start work in a synchronous function and immediately return a function that unsubscribes or cancels it. This standalone example displays the number of windows.

```ts
import { defineApp } from "@weber/runtime";
import { onWindowsChanged } from "@weber/sdk/window";

defineApp({
  mount(root) {
    return onWindowsChanged(({ windows }) => {
      root.textContent = "Windows: " + windows.length;
    });
  }
});
```

Unmounting a view and closing a native window are separate events. Await critical writes in a [close handler](editor.md).

## defineSolidApp(component, options?)

Use this in `src/main.tsx` of a Solid project. The component takes no arguments and returns a `JSX.Element`. The second argument is `Omit<ApplicationOptions, "mount">` and defaults to an empty object.

```tsx
import { createSignal } from "solid-js";
import { defineSolidApp } from "@weber/solid";

function Counter() {
  const [count, setCount] = createSignal(0);
  return <button onClick={() => setCount(n => n + 1)}>{count()}</button>;
}

defineSolidApp(Counter, { title: "Counter" });
```

The adapter calls Solid’s renderer and uses the returned disposer for cleanup. The app exposes the same `mount`, `unmount` and `test` methods as `defineApp`. See the [framework guide](frameworks.md) for integrating a renderer directly.

Implementation files include `sdk/runtime.ts`, `sdk/solid.ts` and `sdk/dev.ts`.
