# Packaging and distribution

The `dist/` directory holds your compiled application. To run it on another machine, use `weber package` to collect the application, runtime and libraries, then distribute the entire output directory.

## Build a Linux package

Run these commands from a [generated project](cli.md). The first command type-checks, compiles and packages the app in `package/`. The second opens it with the bundled host.

```bash
npm run package
./package/weber --app ./package/application
```

A host with `appExecutableProtocol` set to `1` also provides a direct `app-<id>` executable. For the ID `dev.example.hello-weber`, run `./package/app-dev.example.hello-weber`. See `APPLICATION.txt` inside the bundle for the exact command.

| Path | Contents |
| --- | --- |
| `application/app.json` | The [app manifest](config.md) sits alongside verified assets, optional backend and optional native unit. |
| `weber`, `lib/` | Generic host and private runtime libraries. |
| `manifest.json` | Runtime build information, file hashes and optional `applicationExecutable`. |
| `<id>.desktop` | Linux desktop entry pointing to the current package location. |
| `README.txt`, `notices/`, `patches/` | Runtime notes, notices and patches. Keep them with the bundle. |

> **Keep output directories dedicated to builds**
>
> The SDK replaces existing build directories marked by `app.json` and Linux package directories marked by `manifest.json` as a whole. Store personal files elsewhere. A nonempty output directory without the expected marker is rejected. The compiled input directory and package output must be separate, with neither nested inside the other.

## Executable and desktop entry

From the project root, choose an executable name and generate a new desktop entry. The last line requires an unused output filename.

```bash
npm run build
./node_modules/.bin/weber package dist package --executable-name hello-weber
./node_modules/.bin/weber launcher package hello-weber.desktop
```

- Use 1–240 ASCII letters, digits, underscores, hyphens or periods with no leading period. Reserved names include `weber`, `weber-servo`, `application`, `lib`, `notices`, `patches`, `manifest.json`, `README.txt` and `APPLICATION.txt`. Linux also rejects a collision with `<id>.desktop`.
- `launcher` writes an absolute path to the package. After moving it, generate an entry under a fresh filename. To add it to the desktop menu, install the result as `<id>.desktop` in the user's applications directory, typically `~/.local/share/applications/`.

## Runtime lookup order

Building a JIT application requires no Weber host. `dev`, `run`, `panel` and `package` locate an executable in this order.

1. If set, `WEBER_HOST` selects the executable directly. Point it at the `weber` file inside a runtime bundle.
2. For JIT, look for an installed runtime package on the application side, then beside the SDK. `dev` starts in the specified project. Other commands start in the working directory. Both `@hunter2030zero/weber-runtime-<os>-<arch>` and the legacy `@weber/runtime-<os>-<arch>` names are recognized.
3. In a source checkout, try prepared hosts such as `target/package/weber/weber` and development builds. AOT needs a compatible host by this stage.
4. For JIT on a recognized OS and CPU, verify the versioned cache. If the directory is absent, use npm to install the package matching the SDK version, for example `@hunter2030zero/weber-runtime-linux-x64@0.6.0-alpha.5`. This requires the package to exist in your configured registry.

Set `WEBER_CACHE_DIR` to override the cache root. Linux uses `$XDG_CACHE_HOME/weber` when the variable is absolute, otherwise `~/.cache/weber`. Entries are grouped by scope, platform and version, for example `runtimes/hunter2030zero/linux-x64/0.6.0-alpha.5/`. Windows defaults to `%LOCALAPPDATA%/Weber/Cache` and macOS to `~/Library/Caches/Weber`.

## Check host compatibility

If you set `WEBER_HOST`, inspect its build information without opening a window.

```bash
"$WEBER_HOST" --build-info
```

| Symptom | What to check |
| --- | --- |
| `Could not install` | Check availability for your exact platform and version, or choose a prepared host. |
| `Invalid Weber runtime cache` | The SDK leaves invalid caches intact. Move only the version directory identified in the error aside, then retry. |
| `Application file hash mismatch` | Rebuild from source if the contents of `dist` changed. |
| `Runtime file hash mismatch` | Check that `manifest.json`, host and libraries all came from one runtime build. |
| Host protocol error | Packaging requires `appIntegrationProtocol: 1`. Check `bunBackendProtocol: 1` or `nativeBackendProtocol: 1` for the selected backend. |

Packaging through an installed SDK requires a runtime bundle with `manifest.json`. In a source checkout the SDK can also prepare a raw binary through `scripts/package.py`. That path requires `patchelf` on Linux and accepts `WEBER_PYTHON` to select the Python interpreter.

## Local npm archives

With a prepared JIT host at `target/package/weber/weber`, run these commands from the checkout root to create local release files without publishing to npm.

```bash
node scripts/npm-release.mjs target/package/weber/weber
node -p "require('./target/npm/release.json').packages.map(p => p.file)"
```

The resulting `target/npm/` contains `.tgz` archives for the SDK, current platform runtime and initializer plus `release.json`. Set `WEBER_SDK_SPEC` to a `file:` specifier pointing to the SDK archive before `init` to use it as the generated `@weber/sdk` dependency. Check the path again when moving the project.

## Distribution targets

Linux x64 with Wayland is the current validation target. The destination still needs a compatible glibc loader, GPU, EGL and Wayland drivers, and fonts. Before distributing the bundle, try launching, closing, saving and reopening it from a different location.

The Windows and macOS paths are experimental. Windows adds `.exe` to the executable, and macOS builds an `.app` with `Contents/MacOS` and `Contents/Resources/application`. Packaging requires a host matching the packaging OS.

See `sdk/runtime-install.mjs`, `sdk/runtime-package.mjs`, `sdk/toolchain.mjs`, `sdk/build.mjs`, `sdk/launcher.mjs` and `scripts/npm-release.mjs`.
