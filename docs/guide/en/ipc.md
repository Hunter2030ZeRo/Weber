# Backend IPC v1

Use this specification when implementing the other end of the [backend API](backend.md) in a compiled program. IPC is the exchange of messages between processes. The Rust host connects the UI to a single child process, tracks request IDs and delivers replies to the owning window.

## Startup and framing

1. The host launches the backend executable. Read requests from stdin, write replies to stdout, and send all logs to stderr. The host sets `WEBER_APP_DIR` to the working directory and `WEBER_HOST_EXECUTABLE` to its own executable path.
2. Before reading any requests, write the ready packet below and flush stdout within **five seconds**. Supply a string for `runtime`. For optional binary replies add `"bulk":1`.
3. Exchange one compact UTF-8 JSON object per line, terminated by LF. Flush every response. Serialize writes through one writer so concurrent responses cannot interleave.
4. Exit when stdin closes. Do not rely on a final cleanup callback. The host can terminate the backend on shutdown.

```json
{"protocol":1,"ready":true,"runtime":"rust"}
```

Missing or invalid startup fields prevent startup. The SDK’s `poll`, `status` and `blob` operations terminate at the host. Implement only the child-facing messages below.

## One call, one reply

The host assigns a positive integer `id`. Echo it in your reply even if calls finish out of order. The method string is an application-defined name. Treat `params` as JSON and validate its shape.

```jsonl
{"op":"call","id":7,"method":"echo","params":{"text":"Hi"}}
{"id":7,"ok":true,"result":{"text":"Hi"}}
```

In each pair the first line comes from the host. A successful reply requires `result`, even if it is `null`. A failed reply requires `error.message` as a string. Provide `error.name` for callers that distinguish error types.

```jsonl
{"op":"call","id":8,"method":"missing","params":null}
{"id":8,"ok":false,"error":{"name":"MethodNotFound","message":"Unknown method"}}
```

## Subscription and cancellation

After `subscribe`, send zero or more `event` frames with a `value` and one final `end` frame with a Boolean `ok` on completion. For failure include an error object on the end frame. The SDK forwards events to `next` and reports the end via `onEnd` or `onError`.

```jsonl
{"op":"subscribe","id":9,"method":"progress","params":null}
{"id":9,"kind":"event","value":1}
{"id":9,"kind":"event","value":2}
{"id":9,"kind":"end","ok":true,"result":null}
```

The host can send the following line for any outstanding job. Stop producing results, release resources associated with that ID and ignore unknown or completed IDs. No acknowledgment is required.

```json
{"op":"cancel","id":9}
```

Cancellation is best effort. A timeout, explicit unsubscribe or window closure can trigger it. Keep reading stdin while long-running jobs are in progress so you can react. After a window closes, the host discards its queued work. Other windows keep their own requests. Side effects already performed remain in place.

## Limits and failure behavior

| Boundary | Limit | Consequence |
| --- | --- | --- |
| SDK request | 16,000 UTF-16 code units, including serialized envelope | Client rejects before sending |
| Host backend exchange | 48 KiB of UTF-8 for the request | `BackendError` |
| Backend stdout JSON | 1 MiB per line including LF | Oversized or truncated lines break the connection |
| Outstanding work across windows | 128 calls and subscriptions combined, at most 64 subscriptions | Additional requests fail |
| Host writer queue | 128 messages | New submissions can fail while full |
| Event or end frame | 32 KiB of serialized JSON | The host terminates an overflowing subscription |
| Host event backlog | 128 queued events or 2 MiB total | Pending events for the offending ID are dropped and `BackendOverflowError` is sent |
| Bun runner output | 2 MiB queued writes | Writes above the limit fail |
| Pending calls | SDK defaults to 30 s, maximum 60 s | SDK requests cancellation. Host prunes stale calls on subsequent exchanges after 65 s. |
| Binary payload | 32 MiB, one transfer per backend | Concurrent requests fail with `BackendBulkBusy`. Offers expire 65 s after creation. |

The 48 KiB check precedes construction of the child request. Leave room for framing and the ID when bounding input in your backend. The host delivers one event at a time per window and waits for delivery acknowledgment before dispatching another. Coalesce frequent updates at the producer.

A malformed reply, a broken pipe or unexpected EOF can fail the entire bridge. Pending calls without replies fail and active subscriptions get error endings. The host does not automatically restart or replay the work. A well-formed method error affects just its request.

## Binary replies

A native backend can add `"bulk":1` to its ready packet to offer binary responses in a built app. The SDK still sends JSON parameters. There is no binary request body. A request for a snapshot arrives on stdin as a normal `call` with a `blob` field.

```json
{"op":"call","id":10,"method":"snapshot.read","params":null,"blob":"shared"}
```

### Pipe framing

A pipe response may satisfy any requested transport. Write a JSON header followed by LF and **exactly** `length` raw bytes. For the following header the next four bytes could be `41 0A 00 42` in hexadecimal. The next JSON frame starts immediately after `42`, with no extra newline. A truncated pipe payload breaks framing for all requests.

```json
{"kind":"blob","id":10,"transport":"pipe","length":4}
```

### Mapped transports

For Rust, use the repository’s `crates/weber-ipc` crate. Call `Publisher::connect()` once at startup before spawning children. Parse `blob` as `weber_ipc::Transport`. Hold the stdout writer for the entire `publisher.reply(&mut out, id, requested, &bytes)` call. It writes the header and payload as needed, flushes and returns the actual transport. Pass `blob.release` IDs to `publisher.release(id)`.

| Transport | Backing store |
| --- | --- |
| `shared` | Sealed Linux memfd, unlinked macOS POSIX shared memory or an unnamed Windows pagefile mapping |
| `file` | Read-only snapshot of a private temporary file. No persistence guarantee. |
| `pipe` | Binary payload directly after the JSON line, without a handle |

Mapped replies have nonzero `length` and a `handle` field. On Unix, `handle` is zero. The descriptor and little-endian 64-bit request ID travel over a private datagram socket with `SCM_RIGHTS`. On Windows the host duplicates a read-only view of the child’s mapping and sends `{"op":"blob.release","id":10}` so the publisher can release the original handle. Publish immutable snapshots and relinquish write access before sending them.

### Read and retry

The publisher can fall back to a pipe **without rerunning the method** if mapping setup fails or the payload is empty. If receiving a mapped reply fails, the SDK may **call the method again** with `pipe`. Implement reads that can safely run twice. Check `BulkReply.transport` to learn what actually happened.

The host holds the bytes until the SDK fetches them once from the app origin, or until cancellation, expiry, window close or backend failure. The SDK checks the returned byte count. A mapped view can avoid a pipe copy, but creating the snapshot and producing the JavaScript `ArrayBuffer` can still allocate memory.

See `src/backend.rs` for host state, `src/assets.rs` for delivery, `sdk/backend.ts` for the client and `crates/weber-ipc/src` for transport implementations. The [native counter](native.md) demonstrates the base protocol without the optional extension.
