# Native backend

Run a compiled program alongside the UI. The included Rust counter demonstrates one shared state, a method that changes it, and a subscription that tells open views when it changes. Other languages can use the same [IPC protocol](ipc.md).

## Run the Rust counter

From a prepared Weber checkout, create a project with its own Cargo package and lockfile. Use a Rust toolchain that supports edition 2024.

```bash
node sdk/cli.mjs init ../native-counter native
cd ../native-counter
npm install
npm run dev
```

The first `counter.watch` event sets the display to `0` and enables **Increment**. Click once to see `1`. This value lives in the backend process and resets on restart. To start with a different UI, use a command such as `node sdk/cli.mjs init ../my-app react --backend native` from the checkout. This copies the backend, leaving the UI for you to connect.

| File | Responsibility |
| --- | --- |
| `weber.json` | Selects the backend and binary target |
| `backend/Cargo.toml` and `backend/Cargo.lock` | Define and pin build dependencies |
| `backend/src/main.rs` | Handles input lines, counter state, subscribers and output frames |
| `src/main.ts` | Registers the subscription, calls the increment method and cleans up |

## Configure the executable

Choose one form for the `backend` property of `weber.json`. These snippets show the value of that property.

### Build with Cargo

```json
{
  "runtime": "native",
  "cargoManifest": "backend/Cargo.toml",
  "bin": "weber-native-backend"
}
```

`bin` is the Cargo binary target name. Use 1–128 ASCII letters, digits, underscores or hyphens, without a leading hyphen. The SDK runs `cargo build --locked` for that target, reads the executable path from Cargo’s artifact messages and requires one unique executable. Development uses the debug profile. The normal app build adds `--release`.

Keep the lockfile current when changing dependencies. Use `WEBER_CARGO` to select another Cargo executable. Restart `npm run dev` after changing Rust code.

### Supply a prebuilt program

```json
{
  "runtime": "native",
  "executable": "build/my-backend"
}
```

Omit `cargoManifest` and `bin` in this form. The SDK rejects extra properties in either form. Both the specified Cargo manifest and the prebuilt path must resolve to regular files inside the project. A native executable must be nonempty, at most 256 MiB and compatible with the target system. Include any required runtime libraries in your distribution plan.

## Connect the UI to the counter

The example keeps the read and write paths separate. The UI renders events. The button sends a request and lets the subscription update the display. This avoids incrementing the displayed count twice.

```ts
import { invoke, subscribe } from '@weber/sdk/backend';

function connectCounter(button: HTMLButtonElement, output: HTMLElement) {
  const report = (error: Error) => { output.textContent = error.message; };
  const stop = subscribe<number>('counter.watch', null, count => {
    output.textContent = String(count);
  }, { onError: report });
  button.onclick = () => { void invoke<number>('counter.increment').catch(report); };
  return () => {
    button.onclick = null;
    stop();
  };
}
```

Return `connectCounter(button, output)` from `mount` if you use this helper. Here are the methods defined by this example. They are specific to its Rust backend.

| Method | Input | Result |
| --- | --- | --- |
| `counter.read` | `null` | Current unsigned 32-bit count |
| `counter.increment` | `null` | Adds one up to the maximum, notifies watchers and returns the count |
| `counter.watch` | `null` | Subscription with an immediate value followed by updates |
| `echo` | JSON | Same value |
| `info` | `null` | Object containing `runtime` and `pid` |

## Test without opening a window

Close the dev app first. From the generated project directory on Linux, send two requests to the child process. This test uses the default Cargo target directory and ends by closing stdin.

```bash
cargo build --locked --manifest-path backend/Cargo.toml --bin weber-native-backend
backend/target/debug/weber-native-backend <<'EOF'
{"op":"subscribe","id":1,"method":"counter.watch","params":null}
{"op":"call","id":2,"method":"counter.increment","params":null}
EOF
```

Expect the following four lines. JSON key order may differ. ID 1 stays with the subscription. ID 2 completes the call.

```jsonl
{"protocol":1,"ready":true,"runtime":"rust"}
{"id":1,"kind":"event","value":0}
{"id":1,"kind":"event","value":1}
{"id":2,"ok":true,"result":1}
```

If only the first line is missing, check that the program sends and flushes its handshake before waiting for input. Send diagnostics to stderr. This test covers the child’s protocol only. Use `npm run build` and `npm start` to check the UI and host together.

## Package and verify

Run `npm run package`. The SDK copies the program as `backend` or `backend.exe` alongside app resources, records `runtime: "native"`, `protocol: 1` and its SHA-256 in `app.json`, and checks that the host advertises `nativeBackendProtocol: 1`. The host checks the path, size, executable header and digest before launching it.

Linux expects ELF. The experimental Windows and macOS implementations check PE and thin 64-bit Mach-O respectively. Test on the actual deployment platform. The program runs with native privileges and needs no Cargo installation at runtime. A matching digest checks consistency with the manifest and does not identify the publisher.

See `sdk/backend-build.mjs`, `sdk/build.mjs`, `src/assets.rs` and `examples/native/backend/src/main.rs`. Continue with the [backend API](backend.md) or [IPC specification](ipc.md).
