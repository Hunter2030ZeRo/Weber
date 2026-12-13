# Frameworks and Vite

Weber uses Vite to transform your application and Servo to render it. Every renderer follows the same contract. Mount into the element Weber supplies and return a cleanup function when the renderer needs one.

## Choose a renderer

For a new project, pass the template name to [`init`](cli.md). The generator pins versions from `sdk/defaults.json`. This table summarizes the defaults for this SDK.

| Template | Renderer | Vite plugin alongside `weber()` | `check` |
| --- | --- | --- | --- |
| `dom` | DOM + TypeScript | None | `tsc` |
| `solid` | Solid 1.9.9 | `weber()` adds `vite-plugin-solid` | `tsc` |
| `react` | React 19.2.9 | `@vitejs/plugin-react` | `tsc` |
| `vue` | Vue 3.5.44 | `@vitejs/plugin-vue` | `vue-tsc` |
| `svelte` | Svelte 5.57.2 | `@sveltejs/vite-plugin-svelte` | `svelte-check --fail-on-warnings` |
| `angular` | Angular 21.2.25 | `@analogjs/vite-plugin-angular` | `ngc --noEmit` |

The common tools are Vite 7.1.12 and TypeScript 5.9.3. SpiderMonkey JIT is the default. Experimental `--aot` builds reject projects declaring React, Vue, Svelte or `@angular/core`.

The SDK merges the project's `dependencies` and `devDependencies`, then selects `svelte-check`, `@angular/compiler-cli`, `vue-tsc` or regular TypeScript in that order. Angular prefers `tsconfig.app.json` when present. Declaring unused checkers may select the wrong tool.

## Connect a React app

Try replacing `src/main.tsx` in a React template with the following. [`defineApp`](runtime.md) runs the previous cleanup before remounting, allowing React to release its root.

```tsx
import { createRoot } from 'react-dom/client';
import { defineApp } from '@weber/runtime';

defineApp({
  title: 'Hello React',
  mount(root) {
    const app = createRoot(root);
    app.render(<main>Hello Weber</main>);
    return () => app.unmount();
  },
});
```

Pair `app.mount(root)` with `app.unmount()` in Vue. In Svelte, save the result of `mount(App, { target: root })` and pass it to `unmount`. If initialization is asynchronous, as in Angular, track disposal and destroy any instance that finishes starting after cleanup. See `examples/angular/src/main.ts`.

## Vite plugin

`weber(options = {})` from `@weber/sdk/vite` is asynchronous. It returns a promise that resolves to a Vite plugin or an array of plugins. Vite accepts it directly in the plugins list.

```js
// vite.config.mjs
import react from '@vitejs/plugin-react';
import { weber } from '@weber/sdk/vite';

export default {
  plugins: [react(), weber()],
};
```

| Option | Default and behavior |
| --- | --- |
| `project?: string` | Project directory. Defaults to `WEBER_PROJECT_ROOT` and then the current directory. |
| `engine?: 'web' \| 'aot'` | Defaults to `WEBER_BUILD_ENGINE`, then `web`. The CLI selects it for each phase, so usually omit it. |
| `solid?: boolean` | Detects the `solid-js` dependency automatically. `true` opts in to Solid support. `false` skips adding the Solid plugin but retains aliases and deduplication when Solid is declared. |

The `weber:bindings` plugin connects `@weber/runtime`, `@weber/solid`, `@weber/dom` and the browser-facing SDK modules. It rejects Node built-ins such as `node:fs` in UI code. Use the [files API](files.md) or a [backend](backend.md) for those operations.

If `weber:bindings` is missing, the CLI adds it. A web app with an existing `solid()` plugin avoids duplicate transforms. For AOT, replace the standalone `solid()` call with `weber()`.

## Development mount()

Call `mount(): void` from `@weber/sdk/dev` once in the development HTML. The `dom` template generates this structure for you, so skip a second call in application code.

```html
<div id="aot-dom-root"></div>
<script type="module">
  import './src/main.ts';
  import { mount } from '@weber/sdk/dev';
  mount();
</script>
```

Register the app in the entry module first. A missing `#aot-dom-root` or `globalThis.WeberUserApp` throws `Weber application entry did not define an app`. In packages, the host generates HTML and `src/application_bootstrap.js` starts the app. Import shared UI and CSS from your entry module so they do not depend on development-only HTML.

## Development and production builds

- `dev` uses a TCP server on `127.0.0.1` and prints the actual port. Vite HMR updates the UI. Restart the dev command after editing backend code. Keep HTTP for development with a backend because the host rejects HTTPS for that workflow.
- Vite's `root` must match the application directory. Builds reject `build.watch` and custom Rollup `input` or `output`.
- The SDK sets `base: '/'` and emits `web.js` in IIFE format. Override the defaults `target: 'es2020'` and `minify: false` in Vite if needed. Inspect the resulting [application manifest](config.md).

See `sdk/framework.mjs`, `sdk/vite.mjs`, `sdk/dev.ts`, `sdk/dev.mjs`, `sdk/project.mjs` and `sdk/build.mjs`.
