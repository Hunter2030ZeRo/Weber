# System and desktop integration

Use `@weber/sdk/system` to inspect displays, open links in another app and show desktop notifications. Start with the cached platform capabilities to decide which actions to offer.

## Read and refresh system information

| Method | Behavior |
| --- | --- |
| `getSystemInfo(): Readonly<SystemInfo>` | Read the host's current immutable snapshot synchronously. |
| `refreshSystemInfo(): Promise<Readonly<SystemInfo>>` | Request a fresh monitor list, including displays without a Weber window. The SDK waits up to 3 seconds. |
| `onSystemChanged(listener: (info: Readonly<SystemInfo>) => void): () => void` | Receive an initial snapshot and subsequent changes. Call the returned function to unsubscribe. |

Try this in `src/main.ts` of [Your first app](first-app.md).

```ts
import { defineApp } from '@weber/runtime';
import { getSystemInfo, onSystemChanged, refreshSystemInfo } from '@weber/sdk/system';

defineApp({
  mount(root) {
    const summary = document.createElement('output');
    const refresh = document.createElement('button');
    refresh.textContent = 'Refresh displays';
    root.append(summary, refresh);

    function render(info: ReturnType<typeof getSystemInfo>) {
      summary.textContent = info.displays.map(display => {
        const hz = display.refreshMilliHertz;
        const rate = hz === null ? '' : ' @ ' + hz / 1000 + ' Hz';
        return (display.name ?? 'Display') + ' ' + display.width + '×' + display.height + rate;
      }).join(', ');
    }

    const stop = onSystemChanged(render);
    refresh.onclick = () => refreshSystemInfo().then(render).catch(console.error);
    return stop;
  }
});
```

Window resize, focus, movement, theme and scale events can refresh the cache. The subscription shares the [window watcher](window.md), combines rapid changes and suppresses identical system snapshots. A theme change alone may leave the system snapshot unchanged. Read `WindowInfo.theme` through `onWindowsChanged` to follow a specific window.

## SystemInfo and DisplayInfo

`SystemInfo.os` and `architecture` are strings identifying the host build, for example `linux` and `x86_64`. `displays` is a read-only array of up to 32 `DisplayInfo` records. It can be empty.

| Display field | Meaning |
| --- | --- |
| `name` | A string of up to 64 characters or `null`. Do not use it as a stable unique ID. |
| `width`, `height` | Physical display size in pixels, both numbers. |
| `x`, `y` | Numeric position in the desktop layout. On Wayland these coordinates do not grant control over window placement. |
| `scaleFactor` | Numeric scale. For example, 2 means 2 physical pixels per logical pixel along each axis. |
| `refreshMilliHertz` | Refresh rate in millihertz or `null`. Divide by 1,000 to get hertz. |

The read-only `capabilities` object has nine boolean fields. The Linux backend reports the following values. The portal or notification service can still be missing at runtime.

| Linux value | Fields |
| --- | --- |
| `true` | `minimize`, `decorations`, `drag`, `externalUrl`, `notifications` |
| `false` | `restoreMinimized`, `visibility`, `absolutePosition`, `alwaysOnTop` |

## openExternal(url, options?)

`openExternal(url: string, options?: SystemOptions & { ask?: boolean }): Promise<true | null>` hands a URL to the desktop. The calling window must have focus. `ask` defaults to `false`. Set it to `true` to ask the Linux portal to offer a choice of applications.

```ts
import { getSystemInfo, openExternal } from '@weber/sdk/system';

const link = document.createElement('button');
link.textContent = 'Open Weber repository';
link.disabled = !getSystemInfo().capabilities.externalUrl;
link.onclick = async () => {
  try {
    const opened = await openExternal('https://github.com/Hunter2030ZeRo/Weber', {
      ask: true
    });
    if (opened === null) console.info('Chooser cancelled');
  } catch (error) {
    console.error('Could not hand off URL', error);
  }
};
document.body.append(link);
```

On Linux the portal returns `true` when it accepts the handoff or `null` when the user cancels. A successful handoff cannot confirm that the remote page loaded.

- Use an absolute `http` or `https` URL with a host, or `mailto` with a recipient. The Linux limit is 8,192 UTF-8 bytes. Control characters and embedded URL credentials are rejected.
- Non-string input rejects with `TypeError`. Invalid schemes such as `file:`, missing focus and portal errors can reject with `NativeError`. For local documents, use [text files](files.md).

## Show and dismiss notifications

`showNotification(title: string, body?: string, options?: SystemOptions): Promise<NotificationHandle>` submits a plain-text desktop notification. The body defaults to `''`. The frozen handle has one field, `readonly id: number`. Keep the returned handle in the window that created it.

`dismissNotification(notification: NotificationHandle): Promise<void>` requests dismissal. On Linux, a second dismissal, an expired handle or a handle from a different window can produce `Unknown notification`.

```ts
import { showNotification, dismissNotification } from '@weber/sdk/system';

async function announceExport() {
  const alert = await showNotification('Export ready', 'Report saved');
  const dismiss = document.createElement('button');
  dismiss.textContent = 'Dismiss';
  dismiss.onclick = async () => {
    dismiss.remove();
    try {
      await dismissNotification(alert);
    } catch (error) {
      console.warn('Dismiss failed', error);
    }
  };
  document.body.append(dismiss);
  setTimeout(() => dismiss.remove(), 10_000);
}
announceExport().catch(console.error);
```

On Linux, use 1–256 UTF-8 bytes for the title and up to 4,096 for the body. Neither may contain NUL. The host tracks at most 8 notifications per window and 64 overall. It requests a 10-second display lifetime. The desktop decides whether and how long to show the notification. Handles expire after 30 seconds and are pruned on subsequent service work. Closing or navigating the window requests cleanup.

## Cancellation and service limits

`SystemOptions` contains `signal?: AbortSignal`. Pass a signal to `openExternal` or `showNotification` and call `controller.abort()` while waiting to reject with `AbortError`. Dismissal has no signal option. Once an action reaches the desktop, cancelling or timing out cannot guarantee that it was reversed.

On Linux, URL requests and notification operations have separate workers with up to 8 pending requests each. The active URL portal request times out after 30 seconds. The SDK allows 35 seconds for each external URL, show or dismiss request, including queue time.

Source files are `sdk/system.ts`, `src/host.rs`, `src/native.rs`, `src/platform/linux/mod.rs` and `src/platform/linux/system.rs`.
