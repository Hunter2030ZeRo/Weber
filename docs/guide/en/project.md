# Project structure

Develop from the directory containing `weber.json`. Run a compiled app from the directory containing `app.json`.

## Files you edit

```text
hello-weber/
├── weber.json
├── package.json
├── tsconfig.json
├── vite.config.mjs
├── index.html
├── src/
│   ├── main.ts
│   └── style.css
└── backend/         (optional)
```

| File | What goes here | Keep in mind |
| --- | --- | --- |
| `weber.json` | App ID, name, version, entry and backend | Follow the [configuration reference](config.md). |
| `src/main.ts` | UI and event handlers | This is the `dom` template. Other frameworks use different extensions. |
| `src/style.css` | Fonts and layout | Import it from the entry module to include it in the bundle. |
| `index.html` | Development HTML | Preserve `aot-dom-root` and the entry import. |
| `package.json` | Dependencies and npm scripts | Check the local SDK path if you move your checkout. |
| `tsconfig.json`, `vite.config.mjs` | Type checking and bundling | Keep aliases in sync. See [Vite integration](frameworks.md). |
| `backend/` | Shared work or OS integration | Choose [Bun](bun.md) or a [native executable](native.md). |

## Where should this code live?

Change a button’s color in `src/`. To open a file picker, call [files](files.md) without setting up a backend. To share one task queue across windows or run computations in a native program, define methods in a separate process and call them through [backend](backend.md).

Styles or setup added only to the development HTML can disappear in compiled apps. Put shared initialization in the module named by `entry` in `weber.json`. When renaming that module, update the import in `index.html` too.

## Inputs and outputs

| Command | Input | Result |
| --- | --- | --- |
| `npm run dev` | Project and development HTML | Vite server and host window |
| `npm run check` | Project type configuration | Diagnostics or a successful exit |
| `npm run build` | Entry, configuration and dependencies | `dist/app.json`, `web.js`, optional CSS and backend, and a `build.json` build record |
| `npm start` | `dist/` | The most recent compiled app |
| `npm run package` | Project and compatible runtime | A fresh build followed by a distribution directory |

Editing files in `dist/` can break hash checks or lose changes on the next build. Edit the source and rebuild. See the [CLI](cli.md) for arguments and output paths.
