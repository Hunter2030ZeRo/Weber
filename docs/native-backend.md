# Native application backend

Choose the Rust-backed counter example or attach a Rust backend to a UI template.

```sh
node sdk/cli.mjs init ../native-counter native
node sdk/cli.mjs init ../my-app dom --backend native
```

Use `--backend bun` to select Bun with a UI template. The existing `node`
template and string-valued backend entry still select Bun. UI-only apps can
omit a backend.

From the new project, install the UI dependencies and use the usual workflow
with a prepared Weber host.

```sh
npm install
npm run dev
npm run build
npm start
npm run package
```

The SDK runs Cargo in debug mode for development and in release mode for
builds, using the backend package's lockfile. Change the Rust backend and
restart the dev session to recompile it. Vite HMR covers frontend changes.
`WEBER_CARGO` overrides the Cargo executable. The packaged app includes the
compiled backend with its SHA-256 hash, so it does not depend on Cargo at run
time. Platform libraries used by a custom executable remain its responsibility.

## Project metadata

The Rust example selects a Cargo package and binary in `weber.json`.

```json
{
  "runtime": "native",
  "cargoManifest": "backend/Cargo.toml",
  "bin": "weber-native-backend"
}
```

An application that builds its backend separately can instead use
`{"runtime":"native","executable":"build/my-backend"}` as its backend entry.
The input path must resolve to a file inside the project. Supply an executable
built for the same platform as the host. Weber packages it as `backend` or
`backend.exe` and checks the executable header and hash before launching it.

## Wire protocol

The native transport is the same backend protocol v1 used by Vulcan and Bun.
The host runs one backend executable for the application. UTF-8 JSON lines travel
over its private stdin/stdout pipes. Send the ready handshake before replies:

```json
{"protocol":1,"ready":true,"runtime":"rust"}
```

Requests use a positive correlation ID. `call` takes a method and params.
Replies preserve the ID and contain either `ok:true` and `result` or `ok:false`
and an error object. `subscribe` uses the same request envelope. Its replies
use `kind:"event"` with a value or `kind:"end"` with the final result.
`cancel` carries the ID of work or a subscription to stop. Reserve stdout for
these frames and write diagnostic logs to stderr. Exit when stdin closes.

The SDK exposes `invoke` and `subscribe` from `@weber/sdk/backend` to both Bun and
native applications. The host validates the manifest, bounds messages and
queues, and checks the per-application capability before forwarding UI calls.
The sample counter sends updates in response to state changes and removes
subscriptions when cancelled.

[The transport policy](transport-policy.md) applies to the platform as a whole.
It specifies pipes for bounded control traffic and reserves shared memory or
file mappings for larger data where appropriate. The protocol v1 bridge shipped
here uses pipes. It does not negotiate or transfer shared-memory handles.
