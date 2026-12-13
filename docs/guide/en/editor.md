# Saving before close

Keep a note open until its changes are saved. Canceling the file picker should return the user to the same text.

## Decide what closing means

| State at close | Action | Result |
| --- | --- | --- |
| Unchanged or just saved | Return `true` | Close immediately |
| Edited | Wait for the save dialog | Close on success |
| User canceled | Check for `null` and return `false` | Keep editing |
| Already saving or an error occurs | Return `false` | Prevent duplicate saves or allow a retry |

## Complete example

Replace `src/main.ts` in [Your first app](first-app.md). `saveTextFile` asks the user where to write. Lock the editor during the operation so later edits cannot be lost.

```ts
import { defineApp } from "@weber/runtime";
import { saveTextFile } from "@weber/sdk/files";
import { onCloseRequested } from "@weber/sdk/window";

defineApp({
  title: "Scratchpad",
  mount(root) {
    const editor = document.createElement("textarea");
    const save = document.createElement("button");
    const status = document.createElement("p");
    editor.setAttribute("aria-label", "Note");
    save.textContent = "Save as…";
    status.setAttribute("role", "status");
    root.append(editor, save, status);

    let saved = "";
    let busy = false;
    const controller = new AbortController();
    async function saveAs(): Promise<boolean> {
      if (busy) return false;
      busy = editor.readOnly = save.disabled = true;
      const text = editor.value;
      try {
        const file = await saveTextFile(text, "note.txt", {
          signal: controller.signal
        });
        if (!file) {
          status.textContent = "Save canceled";
          return false;
        }
        saved = text;
        status.textContent = "Saved " + file.name;
        return true;
      } catch (error) {
        status.textContent = String(error);
        return false;
      } finally {
        busy = editor.readOnly = save.disabled = false;
      }
    }

    const stop = onCloseRequested(() => {
      if (busy) return false;
      return editor.value === saved || saveAs();
    });
    save.onclick = () => void saveAs();
    return () => {
      stop();
      controller.abort();
      save.onclick = null;
    };
  }
});
```

## Try it

Run `npm run dev`, type a note and close the window. Cancel the save dialog and verify that the text remains. Close again, save and open the result in a UTF-8 editor. After a successful manual save, closing without further edits should skip the dialog.

The example keeps no path to the original file. Each save opens a picker and the next launch starts with an empty note. For recovery, keep a separate draft in [app storage](storage.md).

Each window accepts one close handler. For a tabbed editor, check all tabs inside that handler. See [Windows](window.md) and [Text files](files.md) for limits.
