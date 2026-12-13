# Bun backend

Build a small text meter that counts UTF-8 bytes. The UI collects text, a Bun method calls `node:buffer`, and the window shows the result. No HTTP server or port is needed for the backend.

## Create the project

Start in a prepared Weber source checkout with Bun available on the build machine. The `dom` template creates a plain TypeScript UI. The `--backend bun` option adds a sample backend and configures `weber.json`.

```bash
node sdk/cli.mjs init ../text-meter dom --backend bun
cd ../text-meter
npm install
```

In an existing project, add `"backend": "backend/main.mjs"` to the top level of `weber.json`. The entry path is relative to the project root. The separate `node` template also uses Bun, with a Solid UI.

## Export a method

Replace `backend/main.mjs` with the following module. Keep all `node:` imports on this side. Weber’s Vite plugin rejects them in UI code.

```js
import { Buffer } from 'node:buffer';

export default {
  'text.measure'(params) {
    const text = params?.text;
    if (typeof text !== 'string' || text.length > 1000) {
      throw new TypeError('Expected a short string');
    }
    return { bytes: Buffer.byteLength(text, 'utf8') };
  },
};
```

The runner loads the default export once. It looks up an own function by its exact key, passes the JSON input, and awaits the return value. A missing return becomes `null`. Exceptions cross the bridge as `name` and `message`. Check each argument in the backend even when the UI already validates it.

## Connect the UI

Replace `src/main.ts`. The mount function stays synchronous and starts asynchronous work only when the user clicks.

```ts
import { defineApp } from '@weber/runtime';
import { invoke } from '@weber/sdk/backend';

defineApp({
  title: 'Text meter',
  mount(root) {
    const input = document.createElement('input');
    input.value = 'Weber';
    input.setAttribute('aria-label', 'Text');
    const button = document.createElement('button');
    button.textContent = 'Measure';
    const output = document.createElement('p');
    output.setAttribute('role', 'status');
    root.append(input, button, output);

    button.onclick = async () => {
      button.disabled = true;
      try {
        const result = await invoke<{ bytes: number }>(
          'text.measure', { text: input.value }
        );
        output.textContent = result.bytes + ' bytes';
      } catch (error) {
        output.textContent = error instanceof Error ? error.message : String(error);
      } finally {
        button.disabled = false;
      }
    };
  },
});
```

Run `npm run dev` and click **Measure**. Expect `5 bytes` for `Weber` and `6 bytes` for `웨버`. Paste 1,001 ASCII letters and expect `Expected a short string`. Change the backend, stop the session and run it again. Vite hot reload only updates the UI.

## Stream several results

To report progress, add a method to the same default export. This example sends three updates and finishes. The second argument supplies an `AbortSignal` and an asynchronous `emit` function. Import `setTimeout` from `node:timers/promises` for an abortable delay.

```js
import { setTimeout as delay } from 'node:timers/promises';

export default {
  // Keep 'text.measure' here if the UI still calls it.
  async progress(_params, { signal, emit }) {
    for (let step = 1; step <= 3; step++) {
      await delay(250, undefined, { signal });
      await emit(step);
    }
  },
};
```

Merge the method into the existing object so the file has **one** default export. Use `subscribe` to receive events. In the UI’s `mount`, call `return showProgress(output)` after creating the output element to have Weber unsubscribe during unmount.

```ts
import { subscribe } from '@weber/sdk/backend';

function showProgress(output: HTMLElement) {
  return subscribe<number>('progress', null, step => {
    output.textContent = step + ' / 3';
  }, {
    onEnd: () => { output.textContent = 'Done'; },
    onError: error => { output.textContent = error.message; },
  });
}
```

`emit` only works on a subscription. Awaiting it keeps writes in order, but does not wait for the UI to paint. Keep events small and limit their frequency. Cancellation is cooperative. A synchronous loop cannot observe the abort until it yields.

## Build and diagnose

```bash
npm run check
npm run build
npm start
```

- **Type checking.** The generated TypeScript config covers `src`. For a TypeScript backend, supply a separate config and Bun or Node types.
- **Build.** Set `WEBER_BUN` to override `bun`. Weber runs `bun build --compile` in dev and build. The executable embeds Bun and statically bundled code. Test dynamic imports, native add-ons and data files in the final package. Run `npm run package` after closing the test app.
- **Startup.** Keep module initialization below the five-second handshake limit. Dev backends require the default `http://127.0.0.1` origin. In dev, the working directory and `WEBER_APP_DIR` refer to the project. In a built app they refer to the directory containing the backend executable.
- **Diagnostics.** Ordinary console methods write to stderr. Direct stdout writes can corrupt the protocol. If the backend exits unexpectedly, inspect stderr and restart the app. The backend runs with native app privileges, so expose narrowly defined methods and load trusted code.

See the [API reference](backend.md) and [IPC limits](ipc.md). Implementation files include `sdk/backend-runner.mjs`, `sdk/backend-build.mjs` and `sdk/dev.mjs`.
