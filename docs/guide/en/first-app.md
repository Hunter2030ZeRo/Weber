# Your first app

Build a button that counts clicks and remembers the last saved number when you reopen the window.

## Create a project

Start at the root of the `Weber` checkout from [Quick start](index.md). The `dom` template uses TypeScript and the DOM without a UI framework. Choose a path that does not already exist for `../hello-weber`.

```bash
node sdk/cli.mjs init ../hello-weber dom
cd ../hello-weber
npm install
npm run dev
```

Type a line in the **Notes** window and click **Add** to see it appear in the list. Close the window. Once the development server stops, change the following two files.

## Give the app an identity

Replace `weber.json` with the following. Keeping the template ID can cause other examples with that ID to share your store.

```json
{
  "schemaVersion": 1,
  "id": "dev.example.hello-weber",
  "name": "Hello Weber",
  "version": "0.1.0",
  "entry": "src/main.ts"
}
```

## Connect the button to storage

Replace the contents of `src/main.ts`. The button stays disabled while a read or write is pending. The number only advances after a successful write, so the screen shows the last saved value.

```ts
import { defineApp } from "@weber/runtime";
import { getValue, setValue } from "@weber/sdk/storage";
import "./style.css";

defineApp({
  title: "Hello Weber",
  mount(root) {
    const main = document.createElement("main");
    const button = document.createElement("button");
    const message = document.createElement("p");
    main.append(button, message);
    root.append(main);
    let count = 0;
    button.disabled = true;
    button.textContent = "Loading…";

    function render() {
      button.textContent = "Clicks: " + count;
      button.disabled = false;
    }

    void getValue("clicks").then(value => {
      if (typeof value === "number") count = value;
      render();
    }).catch(error => {
      button.textContent = "Could not load";
      message.textContent = String(error);
    });

    async function increment() {
      button.disabled = true;
      try {
        await setValue("clicks", count + 1);
        count += 1;
        message.textContent = "Saved";
      } catch (error) {
        message.textContent = String(error);
      } finally {
        render();
      }
    }

    button.addEventListener("click", increment);
    return () => button.removeEventListener("click", increment);
  }
});
```

`defineApp` registers the app. Weber calls `mount(root)` to display it. On first launch, `getValue` returns `null` for the missing key, leaving the count at zero. The returned cleanup function removes the listener when the UI unmounts.

## Run it again

```bash
npm run check
npm run dev
```

Click twice. When you see **Clicks: 2** and **Saved**, close the window. Now build a version that runs without a development server.

```bash
npm run build
npm start
```

Expect **Clicks: 2** again with the same user account and app ID. The files in `dist/` still require a host. To ship the app to another computer, [bundle the runtime](distribution.md).

> **Working with multiple windows**
>
> This example assumes one window. If two windows read the same value and each add one, an update can be lost. For a shared counter, perform the increment in a single [backend](bun.md) operation.

Read [Project structure](project.md) to see what each file does, or try [Saving before close](editor.md).
