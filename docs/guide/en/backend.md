# Backend API

Call a method in your app’s [Bun](bun.md) or [native](native.md) process from the UI. Each app instance shares one backend across its windows. A reply goes to the window that asked for it.

```ts
import { invoke, invokeBlob, subscribe } from '@weber/sdk/backend';
```

| What you need | API | When it finishes |
| --- | --- | --- |
| Read a counter once | `invoke` | One result or a rejected promise |
| Follow changes | `subscribe` | The backend ends the stream, it fails, or you unsubscribe |
| Read a binary snapshot | `invokeBlob` | One `ArrayBuffer` plus transfer details |

Use the import above in projects created with `weber init`. They install the local SDK or alias `@hunter2030zero/weber-sdk` as `@weber/sdk`. Configure `backend` in `weber.json` before calling these APIs. Opening the Vite URL in a standalone browser does not start a bridge.

## Method names and values

Use 1–128 ASCII characters. Start with a letter, then use letters, digits, underscores, dots or hyphens. A dot is part of the name. In Bun, `'counter.read'` must be a function on the exported object under that exact key.

```ts
export type BackendValue =
  | null | boolean | number | string
  | BackendValue[] | { [key: string]: BackendValue };
export interface InvokeOptions { timeoutMs?: number }
export interface SubscriptionOptions {
  onError?(error: Error): void;
  onEnd?(): void;
}
export type BulkTransport = 'pipe' | 'shared' | 'file';
export interface BulkReply {
  bytes: ArrayBuffer;
  transport: BulkTransport;
  ipcMicros: number;
}
```

Pass plain JSON values, finite numbers and well-formed strings. Nested `undefined`, functions, symbols, big integers, circular references and non-finite numbers fail serialization. Encode dates and large integer IDs explicitly as strings. The generic type `T` tells TypeScript what you expect. Validate data at runtime if its shape matters.

## invoke()

Use a request when you expect one answer. These examples use the [native counter](native.md).

```ts
declare function invoke<T extends BackendValue = BackendValue>(
  method: string, params?: BackendValue, options?: InvokeOptions
): Promise<T>;
```

```ts
import { invoke } from '@weber/sdk/backend';

async function readCount() {
  const value = await invoke('counter.read', null, { timeoutMs: 2000 });
  if (typeof value !== 'number') throw new TypeError('Expected a number');
  return value;
}
```

- `params` defaults to `null`. Pass `null` explicitly to supply only the third argument.
- `timeoutMs` defaults to 30,000. Use 1–60,000 ms. While requests are pending the SDK schedules a poll every 8 ms, so the deadline is checked when the next poll runs.
- On timeout, the SDK asks the backend to cancel and rejects with `BackendTimeoutError`. Work may already have completed. Read the counter again before deciding whether to repeat an increment.

## subscribe()

Subscribe once during mount. Keep the returned function and call it during cleanup. No timeout option applies to a subscription.

```ts
declare function subscribe<T extends BackendValue = BackendValue>(
  method: string, params: BackendValue, next: (value: T) => void,
  options?: SubscriptionOptions
): () => void;
```

```ts
import { subscribe } from '@weber/sdk/backend';

function watchCount(output: HTMLElement) {
  return subscribe<number>('counter.watch', null, value => {
    output.textContent = String(value);
  }, {
    onEnd: () => { output.textContent = 'Stopped'; },
    onError: error => { output.textContent = error.message; },
  });
}

// In mount(root), after creating an output element:
// const stop = watchCount(output);
// return () => stop();
```

- `params` is required. Use `null` when there is no input. A missing callback, invalid method name or unavailable connection can throw **synchronously** while registering.
- `next` receives each event value. The backend decides whether to send an initial snapshot. Delivery uses native wakeups. The SDK logs exceptions thrown by callbacks and does not wait for async callbacks.
- A successful end calls `onEnd()` with no arguments. A failed end calls `onError(error)` instead. The final result of a streaming method is discarded. Send the last value as an event.
- Calling `stop()` removes the local listener and requests cancellation. Repeating it has no effect. Local cancellation does not call `onEnd`. Closing a window cancels its outstanding work.

## invokeBlob()

Read up to 32 MiB from an **idempotent** method on a native backend advertising `bulk: 1`. Use the built app with `npm start` or a packaged app on the web UI path. The Vite dev server, standard Bun runner and unmodified counter template do not offer this extension.

```ts
declare function invokeBlob(
  method: string, params?: BackendValue,
  options?: InvokeOptions & { transport?: BulkTransport }
): Promise<BulkReply>;
```

```ts
import { invokeBlob } from '@weber/sdk/backend';

// Your native backend must implement snapshot.read.
async function readSnapshot() {
  const reply = await invokeBlob('snapshot.read', null, { transport: 'shared' });
  console.log(reply.transport, reply.ipcMicros, reply.bytes.byteLength);
  return new Uint8Array(reply.bytes);
}
```

`params` defaults to `null`. The default transport is `shared`. You can request `file` for a temporary snapshot or `pipe` for raw bytes. Inspect `reply.transport` for the actual path. If the host rejects a mapping with `BackendMappingError`, the SDK can call the method again over `pipe`. Each request and the subsequent fetch have separate timeouts.

`ipcMicros` measures time from host request creation to receipt of the payload, including backend work. It excludes the subsequent fetch, JavaScript decoding and rendering. See [IPC and binary frames](ipc.md) to implement the sender.

## Handling failures

| Symptom or error name | What to check |
| --- | --- |
| `TypeError` or `RangeError` | Use JSON, validate timeouts and keep the entire encoded request within 16,000 UTF-16 code units. |
| `This application has no backend connection` | Check `weber.json`, rebuild and launch in Weber. |
| `BackendAccessError` | The host rejected access. Initiate the call from the active top-level app document. |
| `BackendError` | Read `error.message`. Check the process, method name and capacity. The host allows 128 pending requests including up to 64 subscriptions across all windows. |
| `BackendTimeoutError` | Check whether work finished before retrying. |
| `BackendOverflowError` | Reduce event size or frequency. Resubscribe and request a fresh snapshot. |
| `BackendBulkBusy` | Await the previous transfer before requesting another. One slot is shared across windows. |
| `Backend bulk replies unavailable` | Check the launch mode and the backend’s handshake. |

Application methods can also return their own error names and messages. Catch promise rejections and handle subscription errors separately. The bridge does not restart a failed backend or replay work. See `sdk/backend.ts`, `src/backend.rs` and `src/host.rs`.
