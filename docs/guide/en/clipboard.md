# Text clipboard

Use `@weber/sdk/clipboard` for explicit Copy and Paste commands. Both operations require the calling native window to have keyboard focus. A focused text field inside a background window is insufficient.

## Copy and preview text

Trigger the operation from the user's action and report the result. Render clipboard text with `textContent` so markup appears literally.

Try this in `src/main.ts` of [Your first app](first-app.md).

```ts
import { defineApp } from '@weber/runtime';
import { readText, writeText } from '@weber/sdk/clipboard';

defineApp({
  mount(root) {
    const input = document.createElement('textarea');
    const copy = document.createElement('button');
    const paste = document.createElement('button');
    const preview = document.createElement('pre');
    copy.textContent = 'Copy text';
    paste.textContent = 'Preview clipboard';

    async function run(action: 'copy' | 'paste') {
      copy.disabled = paste.disabled = true;
      try {
        if (action === 'copy') {
          await writeText(input.value);
          preview.textContent = 'Copy submitted';
        } else {
          const text = await readText();
          preview.textContent = text === '' ? 'Empty clipboard' : text;
        }
      } catch (error) {
        preview.textContent = String(error);
      } finally {
        copy.disabled = paste.disabled = false;
      }
    }

    copy.onclick = () => run('copy');
    paste.onclick = () => run('paste');
    root.append(input, copy, paste, preview);
  }
});
```

## readText()

`readText(): Promise<string>` returns the current system clipboard text. On Wayland, no selection yields `''`. An offer containing only an unsupported format, such as an image, rejects the promise. Avoid treating every failure as an empty clipboard.

The Linux implementation tries `text/plain;charset=utf-8`, `UTF8_STRING` and `text/plain` in that order. A read must decode as UTF-8 and fit within **256 KiB (262,144 bytes)**. Oversized data is rejected instead of truncated.

## writeText(text)

`writeText(text: string): Promise<void>` submits a plain-text offer. An empty string is valid. A non-string or a string containing NUL raises `TypeError` through the promise. More than 262,144 UTF-8 bytes raises `RangeError`. Use `new TextEncoder().encode(text).byteLength` to check size.

> **Wayland clipboard lifetime**
>
> Resolution means the offer has been sent to the compositor. A receiving app may request the bytes later. Weber serves them while it runs and owns the selection. Clipboard contents can disappear on exit unless another service retains them.

## Troubleshoot a failed request

| Symptom | What to check |
| --- | --- |
| `Clipboard requires the calling window to have focus` | Return to the calling window and retry from a button or keyboard command. See [currentWindow](window.md). |
| `Clipboard has no supported text format` | Ask the user to copy plain text from the source app. |
| `Clipboard request limit reached` | The Linux service allows 16 outstanding requests across windows and browser clipboard operations. Avoid repeated submissions. |
| Timeout | Wayland transfers have a 3-second deadline. The SDK stops waiting after 10 seconds. A submitted write may still complete. |
| `Clipboard API unavailable` | Check the installed runtime for `clipboardProtocol 1`. A regular browser tab does not provide the native bridge. |

Neither method takes an `AbortSignal`. Closing or navigating the window discards pending results. Use [app storage](storage.md) to keep a draft between launches.

Source files are `sdk/clipboard.ts`, `src/native.rs`, `src/platform/linux/clipboard.rs` and `src/platform/linux/clipboard_wayland.rs`.
