# Project configuration and app manifest

Edit `weber.json` in the project. During `weber build` the SDK generates `app.json` for the host. Each file has its own fields and validation rules, so a successful build can still fail to load.

## Write weber.json

Save this complete configuration at the project root for a JIT app with a `src/main.ts` entry.

```json
{
  "schemaVersion": 1,
  "id": "dev.example.hello-weber",
  "name": "Hello Weber",
  "version": "0.1.0",
  "entry": "src/main.ts"
}
```

| Field | Type and meaning |
| --- | --- |
| `schemaVersion` | Required number. Use `1`. The string `"1"` is rejected. |
| `id` | Required string of 1–200 ASCII letters, digits, `.`, `-` or `_`. Omit underscores when targeting macOS bundles. |
| `name` | Required, nonempty display name. The host accepts at most 1,024 UTF-8 bytes. Used for the initial document title and Linux launcher. |
| `version` | Required string. The host accepts at most 100 UTF-8 bytes. The SDK does not enforce SemVer. Use a nonempty value for a macOS bundle. |
| `entry` | Required string pointing to an existing module within the project. Relative paths start at the project root. The resolved file must stay inside the project even through symlinks. |
| `backend` | Optional. Omit it to run without a backend process. Otherwise choose one of the forms below. |

> **The application ID selects the data directory**
>
> Two apps with the same `id` use the same [storage](storage.md). Both `dom` and `notes` start with `dev.weber.notes`. Assign a unique ID when copying a template and plan a data migration before changing it after release.

Both `dev` and `build` read the metadata. `check` only runs the type checker. When moving the entry module, also update its generated import in the development `index.html`. The build reads `entry` directly, while the dev server loads modules from HTML.

## Backend settings

Merge one of the following fragments into the top-level object. Each path starts at the project root.

### Bun

```json
{ "backend": "backend/main.mjs" }
```

[Bun](bun.md) compiles the entry and runner into one executable. Use `WEBER_BUN` to override the default `bun` command.

### Cargo

```json
{
  "backend": {
    "runtime": "native",
    "cargoManifest": "backend/Cargo.toml",
    "bin": "weber-native-backend"
  }
}
```

For a [native backend](native.md), `bin` names a Cargo binary target. Use up to 128 ASCII letters, digits, underscores or hyphens, without a leading hyphen. Include `Cargo.lock` because Weber calls `cargo build --locked`. `dev` uses the development profile and `build` uses release. Override `cargo` with `WEBER_CARGO`.

### Prebuilt executable

```json
{ "backend": { "runtime": "native", "executable": "bin/helper" } }
```

Choose either `executable` or the pair `cargoManifest` and `bin`. Unknown native settings are rejected. Supply a nonempty regular executable of at most 256 MiB that matches the target platform and the [IPC protocol](ipc.md).

## Read the build output

Inspect these files in the default output. Keep your application's own settings separate, because the host rejects unknown fields in `app.json`.

| File | Purpose |
| --- | --- |
| `dist/app.json` | Host-facing manifest containing `schemaVersion`, `id`, `name`, `version` and `assets`. |
| `dist/web.js` | Required web bundle, also included in AOT builds. |
| `dist/style.css` | Default filename when CSS is emitted. The host links all registered styles with a MIME type starting with `text/css`. |
| `dist/backend` | Present only when a backend is configured. Named `backend.exe` on Windows. |
| `dist/app.so` | Native unit for an AOT build. |
| `dist/build.json` | Records `sdkVersion`, `project`, `entry`, `entrySha256`, `engines` and `nativeOptimization`. May contain local paths and is excluded from the standard package. |

Keys in `assets` are URL paths beginning with `/`, such as `/web.js`. Each value contains a relative `file` path, a lowercase hexadecimal `sha256` digest and a `mime` response type. Inspect the generated web entry from the project root.

```bash
node -p "require('./dist/app.json').assets['/web.js']"
```

The compiled `backend` contains `runtime`, `file` and `sha256` plus `bunVersion` for Bun or `protocol: 1` for native. The AOT `nativeUnit` contains `file` and `sha256` and must be paired with `engine` containing `hermesRevision` and `abi`.

The host also recognizes optional `windowDecorations` (defaults to `true`) and `parallelModuleList` (asset route for the Linux module list). This SDK build does not copy those keys from `weber.json`. Use the [window API](window.md) to change decorations.

## Load limits and errors

| Item | Host limit |
| --- | --- |
| `app.json` | Up to 1 MiB, schema `1` |
| `assets` | At most 1,024 entries and 64 MiB total |
| Individual asset or `app.so` | Up to 16 MiB per file |
| Asset route and MIME | No `?` or `#` in routes. MIME must be a valid HTTP header value of at most 200 bytes |
| Backend | Up to 256 MiB. Cannot also be served as an asset |

`Application file hash mismatch` means a file differs from its recorded digest. Edit the source, rerun `npm run build` and [package again](distribution.md). `Application assets too large` can occur even if each file fits. Check `assets` in `dist/app.json` for large fonts, media and source maps.

See `sdk/project.mjs`, `sdk/build.mjs`, `sdk/backend-build.mjs` and `src/assets.rs`.
