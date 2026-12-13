# CLI and project creation

Use `weber` to create and check a project, compile it and package it with a desktop runtime. Each command takes a specific kind of directory.

## Run the CLI

From the checkout root, invoke the CLI with `node sdk/cli.mjs`. Inside a generated project, install dependencies and use the npm scripts or `./node_modules/.bin/weber`. These examples use Linux.

```bash
node sdk/cli.mjs --help
node sdk/cli.mjs init ../hello-weber dom
cd ../hello-weber
npm install
npm run check
npm run build
npm start
```

The target directory for `init` **must not exist yet**. If you already created the app, start at `cd`. The last command opens the compiled app with the selected [runtime](distribution.md). For live updates while editing, use `npm run dev`.

If your npm registry carries the initializer and SDK, you can also scaffold a new project without a checkout. Arguments after `--` go to the initializer. Running and packaging the app also require an available runtime.

```bash
npm create @hunter2030zero/weber-app@0.6.0-alpha.5 hello-react -- react
cd hello-react
npm install
npm run build
```

## Commands

`PROJECT` is the source directory containing `weber.json`, `APPLICATION` is the compiled directory containing `app.json`, and `PACKAGE` contains the host together with `application/`. Explicit relative paths resolve from the working directory. Brackets indicate optional arguments.

| Command | Behavior and constraints |
| --- | --- |
| `weber init PROJECT [TEMPLATE] [--backend TYPE]` | Scaffold a new directory. Defaults to `solid`. `TYPE` accepts `bun` or `native`. Install dependencies separately. |
| `weber dev PROJECT` | Start a loopback Vite server and a SpiderMonkey host. A configured backend is built once at startup. |
| `weber check PROJECT` | Run the [framework type checker](frameworks.md). Use `build` to validate application metadata and compile the backend. |
| `weber build PROJECT [OUTPUT] [--aot]` | Type-check and compile to `PROJECT/dist` or an explicit directory. The default produces a web bundle. |
| `weber run APPLICATION [--web]` | Open an existing build. For dual builds, `--web` selects the SpiderMonkey entry. |
| `weber panel APPLICATION` | Run a JIT-only build as a Wayland panel on Linux with a `layer-shell` host. |
| `weber package APPLICATION OUTPUT [--executable-name NAME]` | Copy a compiled app and the runtime for this platform into a separate directory. |
| `weber launcher PACKAGE OUTPUT.desktop` | Create a new Linux desktop entry. Leaves existing files and the desktop menu untouched. |

Run with no arguments or `--help` for the usage summary. `init --help` and `init -h` also work. Invalid arguments and failed subprocesses cause the CLI to print an error to stderr and exit with code `1`.

## Choose a template

| Template | Starting point | Default backend |
| --- | --- | --- |
| `solid` | Solid counter | None |
| `dom` | Notes list with DOM and TypeScript | None |
| `react`, `vue`, `svelte`, `angular` | Component and Vite setup for each renderer | None |
| `node` | Solid and backend calls | Requires Bun |
| `native` | DOM and Rust counter | Requires native |
| `windows` | Multiple windows and clock events with Solid | Bun |
| `shell` | DOM and Hyprland integration | Bun |
| `notes`, `workbench` | Solid notes app and workbench examples | None |

The `node` and `native` presets reject a conflicting backend. For other templates, `--backend` copies backend files from the chosen preset and updates `weber.json`. UI calls stay unchanged, so keep the supplied backend for examples such as `shell` and `windows` that depend on specific handlers.

## npm scripts and AOT

The generated `dev`, `check` and `build` scripts pass `.` to the corresponding CLI commands. `npm start` runs only `weber run dist`. `npm run package` rebuilds before invoking `weber package dist package`. To choose an executable name, run the two steps directly from the project root.

```bash
npm run build
./node_modules/.bin/weber package dist package --executable-name hello-weber
./package/hello-weber
```

The `solid`, `dom`, `node`, `windows`, `notes` and `workbench` templates also generate `build:aot` and `package:aot` scripts. Experimental `--aot` needs a Linux source checkout, Static Hermes tools and a matching host. It produces both web and native entries. Even with `--web`, the host validates the native ABI at load time. Rebuild with the default options for a JIT-only host.

## Project creation API

A Node.js tool that depends on the SDK by its published name can import `@hunter2030zero/weber-sdk/init`. Tools inside generated projects use `@weber/sdk/init` because the SDK is installed under a local alias.

```js
import { initArguments, initFromArgs } from '@hunter2030zero/weber-sdk/init';

try {
  await initFromArgs(process.argv.slice(2), `Usage: make-app ${initArguments}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
```

- `initArguments` is the string `PROJECT [TEMPLATE] [--backend bun|native]`.
- `initFromArgs(args, usage)` takes a string array without the command name and a usage string. It returns `Promise<void>`. A leading `-h` or `--help` prints the usage text and skips file creation.
- Malformed arguments reject with `Error(usage)`. Unknown templates, existing destinations and filesystem failures propagate their own errors. If creation stops halfway, inspect the output and retry with a fresh path.

See `sdk/cli.mjs`, `sdk/init.mjs`, `sdk/project.mjs` and `create-app/cli.mjs`. Continue with [project configuration](config.md) and [packaging](distribution.md).
