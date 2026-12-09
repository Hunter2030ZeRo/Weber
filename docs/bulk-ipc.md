# Native backend bulk replies

A native backend may include `"bulk":1` in its protocol v1 ready frame.
Regular calls, cancellation and subscription events still use bounded JSON
lines over the private stdio pipes. Packaged apps can call
`invokeBlob(method, params, {transport})` from `@weber/sdk/backend` for a
backend method that returns bytes. The method must be idempotent so a rejected
mapping can be requested again over the pipe. Legacy backends still use the
ordinary JSON v1 API.

A native application can use the `weber-ipc` Rust crate. At process startup,
call `Publisher::connect()` once. For a call with a `blob` transport, pass the
request ID and data to `Publisher::reply` while holding the stdout writer. Pass
`blob.release` IDs back to the publisher. Other languages can implement the
same wire format. The opt-in transport is currently for backend-to-frontend
replies in packaged applications.

| Mode | Data path |
| --- | --- |
| `pipe` | Exactly the declared byte count follows the JSON header on stdout |
| `shared` | Linux sealed memfd, macOS unlinked POSIX shared memory, Windows unnamed pagefile section |
| `file` | Read-only mapping of a private temporary file snapshot |

Unix sends each descriptor with its request ID over a private inherited
datagram socket using SCM_RIGHTS. Windows duplicates a section handle from
the known backend process with read-only access and releases the backend
handle after acknowledgment. No path or operating system handle is exposed to
renderer JavaScript. Choosing a mode does not guarantee it is in use. The
backend falls back to a binary pipe reply if it cannot publish a mapping,
and the returned transport reports what actually happened.

A reply has `kind: "blob"`, `id`, `transport`, `length` and a platform
handle marker for mapped modes. Weber accepts at most one outstanding reply
and 32 MiB per payload, rejects mismatched and truncated frames, and consumes
the payload through a single-use capability-protected app-origin URL.
Cancellation, window close and process exit release the transfer. The
backend is trusted native app code and must relinquish write access to file
snapshots before sending them. File mode is a snapshot of the supplied bytes,
with no persistence or fsync guarantee.

Mappings avoid moving bulk data through the process pipe. Weber retains the
read-only view and hands its owning Bytes buffer to Servo's Fetch channel
without copying the mapped bytes. The pipe path hands over its receiving
buffer the same way. Requests with subresource integrity metadata still use
Servo's buffered integrity validation path. Creating the snapshot from an
existing buffer, consuming the response in JavaScript and decoding to editor
text may allocate and copy. Report IPC time and actual editor display time
separately when measuring this path.
