# App storage

Use `@weber/sdk/storage` to keep preferences and small JSON documents between launches. Windows in the same host share the store, so a second window can read a draft saved by the first.

## Restore a preference

Read a value at startup, validate its shape and save changes from the UI. Here an absent or malformed setting falls back to light mode.

Try this in `src/main.ts` of [Your first app](first-app.md).

```ts
import { defineApp } from '@weber/runtime';
import { getValue, setValue } from '@weber/sdk/storage';

defineApp({
  mount(root) {
    const style = document.createElement('style');
    style.textContent = ':root[data-theme="dark"] { color-scheme: dark; }';
    root.append(style);
    async function setupTheme() {
      const saved = await getValue('theme');
      const page = document.documentElement;
      page.dataset.theme = saved === 'dark' ? 'dark' : 'light';

      const button = document.createElement('button');
      button.textContent = 'Current theme: ' + page.dataset.theme;
      button.onclick = async () => {
        button.disabled = true;
        try {
          const next = page.dataset.theme === 'dark' ? 'light' : 'dark';
          await setValue('theme', next);
          page.dataset.theme = next;
          button.textContent = 'Current theme: ' + next;
        } catch (error) {
          console.error('Theme was not saved', error);
        } finally {
          button.disabled = false;
        }
      };
      root.append(button);
    }
    setupTheme().catch(console.error);
  }
});
```

Use a CSS selector such as `:root[data-theme="dark"]` to style that state. This example updates the attribute only after the write succeeds.

## Read, write and delete

`StorageArea` is `'config'` for preferences or `'data'` for app content. The default is `'config'`. The same key in the two areas holds independent values.

| Method | Promise result |
| --- | --- |
| `getValue<T extends StorageValue = StorageValue>(key: string, area?: StorageArea)` | `T` or `null`. The generic supplies a compile-time type only. Check values read from older versions. |
| `setValue(key: string, value: StorageValue, area?: StorageArea)` | `void` after inserting or replacing the whole value. Objects are replaced, with no property merge. |
| `removeValue(key: string, area?: StorageArea)` | `true` if the key was removed, `false` if already absent. |
| `listKeys(area?: StorageArea)` | `string[]` listing the keys in that area. |
| `getAppPaths()` | `AppPaths` with string fields `config`, `data` and `cache`. This query creates no directories. |

A missing key and a stored `null` both read back as `null`. If that distinction matters, store a wrapper object such as `{ value: null }` or inspect the key list.

```ts
import { getValue, listKeys, removeValue, setValue } from '@weber/sdk/storage';

async function inspectDraft() {
  await setValue('demo.draft', null, 'data');
  console.log(await getValue('demo.draft', 'data')); // null
  console.log((await listKeys('data')).includes('demo.draft')); // true
  console.log(await removeValue('demo.draft', 'data')); // true
  console.log(await removeValue('demo.draft', 'data')); // false
}
inspectDraft().catch(console.error);
```

## Allowed keys, values and quotas

| Item | Accepted input or limit |
| --- | --- |
| Key | 1–96 ASCII letters, digits or `.`, `_`, `-`. Use `editor.font-size`, for example. |
| `StorageValue` | `null`, booleans, finite numbers, strings, arrays of these values and objects with string keys and these values, recursively. |
| Value | 1 MiB (1,048,576 bytes) per encoded JSON value. Quotes and escapes count. |
| Area | Up to 128 keys and 16 MiB (16,777,216 bytes) for the entire serialized store, including keys and punctuation. |
| Shared worker | 32 pending requests and a 4 MiB budget for queued or running request payloads. |

A size estimate for JSON-compatible input is `new TextEncoder().encode(JSON.stringify(value)).byteLength`. Invalid values such as `undefined`, `NaN`, `Infinity`, functions, symbols, bigints and cyclic objects cause rejection. The SDK raises `RangeError` for an oversized serialized value. Invalid keys, a full queue or disk failures can reject with `NativeError`.

## Where the data lives

The host chooses the application ID from the packaged manifest, then `WEBER_APP_ID`, then `dev.weber.demo`. Under each OS base directory it appends `weber/apps/<sha256-of-id>/<area>`. Changing the ID selects a different store. Check `getAppPaths()` if a development build seems to have lost its data.

Only `config` and `data` have a `store.json`. The returned `cache` path is informational. Servo browser storage uses a separate `browser-profile` directory. Use [text files](files.md) when the user should choose the destination.

## Ordering and recovery

A worker processes individual requests in order. Writes sync a temporary file and replace the area's store atomically. A read followed by a write is still two operations. Two windows editing one object can overwrite each other. Keep one writer for shared state or use distinct keys per draft.

The SDK stops waiting after 30 seconds. A submitted write can still complete, so re-read the key before retrying. The store has no `AbortSignal` option. Malformed or oversized store files cause an error even on writes. Preserve a copy for recovery before repairing a damaged store.

Source files are `sdk/storage.ts` and `src/storage.rs`.
