# Text files

Use `@weber/sdk/files` when a user wants to open a local UTF-8 document or save a copy. The desktop shows the chooser and the Rust host performs the I/O. No Bun backend is required.

## Open and save a copy

Start a request from the **focused native window**. The chooser can take focus while the request is pending. This example leaves the editor unchanged when the user cancels.

Try this in `src/main.ts` of [Your first app](first-app.md).

```ts
import { defineApp } from '@weber/runtime';
import { openTextFile, saveTextFile } from '@weber/sdk/files';

defineApp({
  mount(root) {
    const editor = document.createElement('textarea');
    const open = document.createElement('button');
    const save = document.createElement('button');
    const status = document.createElement('output');
    open.textContent = 'Open';
    save.textContent = 'Save a copy';
    root.append(editor, open, save, status);

    async function run(action: 'open' | 'save') {
      open.disabled = save.disabled = editor.readOnly = true;
      try {
        if (action === 'open') {
          const file = await openTextFile();
          if (file) editor.value = file.text;
          status.textContent = file ? 'Opened ' + file.name : 'Cancelled';
        } else {
          const file = await saveTextFile(editor.value, 'copy.txt');
          status.textContent = file ? 'Saved ' + file.name : 'Cancelled';
        }
      } catch (error) {
        status.textContent = String(error);
      } finally {
        open.disabled = save.disabled = editor.readOnly = false;
      }
    }
    open.onclick = () => run('open');
    save.onclick = () => run('save');
  }
});
```

Opening a new document replaces the draft on success. For an editor with unsaved changes, ask before replacing the draft and use [onCloseRequested](window.md) to handle a close request.

## openTextFile(options?)

`openTextFile(options?: FileOptions): Promise<TextFile | null>` opens a chooser for one file. `TextFile` contains `name: string` (display name) and `text: string` (decoded content). Cancelling in the chooser resolves to `null`. An empty file returns an object with `text: ''`.

On Linux the chooser must return one local file URI. The host accepts a regular file of up to **262,144 bytes (256 KiB)** and rejects invalid UTF-8, oversized files and a symbolic link at the final path component. It does not guess another encoding.

## saveTextFile(text, name?, options?)

`saveTextFile(text: string, name?: string, options?: FileOptions): Promise<SavedFile | null>` lets the user choose the destination each time. The chosen name can differ from your suggestion. `SavedFile` contains only `name: string`. Neither function returns a path or a reusable file handle.

| Parameter | Rule | Rejection |
| --- | --- | --- |
| `text` | A string up to 262,144 UTF-8 bytes. Check `new TextEncoder().encode(text).byteLength` for non-ASCII input. | `RangeError` |
| `name` | Defaults to `note.txt`. Use a base name of 1–255 UTF-8 bytes. No slashes, backslashes or NUL. The names `.` and `..` are invalid. | `TypeError` |
| `options` | `FileOptions` accepts an optional `signal: AbortSignal` for either method. To keep the default name, pass `undefined` as the second argument. | `AbortError` on abort |

On Linux Weber writes and syncs a temporary file in the destination directory, preserves an existing regular file’s permissions and renames the temporary file over the destination. If replacement has already been issued, cancelling cannot undo it. The API does not detect edits by another program.

## Cancellation and timeouts

Distinguish the user closing the dialog (`null`) from the app cancelling the request (a rejected promise). A signal that has already fired prevents the chooser from opening. Create a fresh controller for each new request.

```ts
import { openTextFile } from '@weber/sdk/files';

async function selectWithinOneMinute() {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 60_000);
  try {
    const file = await openTextFile({ signal: controller.signal });
    return file ? file.text : null;
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') {
      console.info('Open cancelled by app');
      return null;
    }
    throw error;
  } finally {
    clearTimeout(timer);
  }
}
```

Linux uses the XDG desktop portal via D-Bus. A single worker processes up to four outstanding requests across windows, one at a time. The active chooser has a 120-second deadline. The SDK deadline is 125 seconds including queue time. Closing or navigating the requesting window cancels outstanding requests.

If the chooser fails to appear, verify focus and the desktop portal first. `File request limit reached` means previous operations are still outstanding. After a save timeout, check the destination before trying again. For automatic draft saving without dialogs, see [app storage](storage.md).

Source files are `sdk/files.ts`, `src/files.rs`, `src/native.rs` and `src/platform/linux/files.rs`.
