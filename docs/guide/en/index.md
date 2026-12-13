# Quick start

Build a desktop app with HTML, CSS and TypeScript using Weber.

> **Developer alpha**
>
> This guide assumes Linux x64 and a Wayland session.

## Prepare your environment

Weber uses a Rust host to open native windows and Servo to render web content inside them. To build both from source, install these tools first.

- **Build tools** — `rustc` and `cargo` with Rust 2024 edition support, a C/C++ toolchain, CMake, Ninja, Git, Python 3 and `pkg-config`
- **System libraries** — Servo development dependencies including Wayland, EGL, OpenGL, fontconfig and FreeType
- **Web tools** — a Node.js version compatible with Vite 7, npm and pnpm

## Build Weber

Start in an empty workspace. The first build compiles a browser engine, so allow extra time. The third command selects the revision this guide describes.

```bash
git clone https://github.com/Hunter2030ZeRo/Weber.git
cd Weber
git switch --detach 86e3545
bash scripts/bootstrap.sh
bash scripts/run.sh
```

You should see a demo window for testing input and rendering. Close it to return to your terminal. To reopen the same build, run just `bash scripts/run.sh`.

`bootstrap.sh` applies Weber patches to a pinned Servo 0.8.0 checkout, installs and builds the UI under `app/`, then produces `target/debug/weber-servo`. The default engine is SpiderMonkey JIT. Your first app needs neither Bun nor Static Hermes.

## Next steps

- **Build something** — [Your first app](first-app.md) walks through a counter that remembers its value. Stay in the `Weber` directory.
- **Find a feature** — [API overview](api.md) maps tasks to SDK modules.
- **Learn the model** — [Runtime architecture](architecture.md) traces a request from the UI to the host and backend.
- **Stuck?** Look up a terminal message in [Troubleshooting](troubleshooting.md).

This guide covers [Weber 86e3545](https://github.com/Hunter2030ZeRo/Weber/tree/86e35455de2767f9068004d28dd0aca103e5e0a8), SDK `0.6.0-alpha.5`. Windows x64 and macOS implementations are experimental. See [Distribution](distribution.md) for prebuilt package requirements.
