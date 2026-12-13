# Testing and compatibility

Check your own app with the host you plan to ship. If you also change Weber itself, run the source tests that exercise the affected component.

## Test a generated app

Start in the directory that contains your app's `weber.json`. Close the development window before proceeding to the build.

```bash
npm run check
npm run dev
npm run build
npm start
```

`check` selects a checker for the project. Depending on the dependencies, this can be `svelte-check`, Angular's `ngc`, `vue-tsc` or `tsc`. A clean check establishes that the selected compiler accepted the project. Interact with both the Vite development window and the compiled app to catch differences in resource loading and startup.

| Try this | Expected observation |
| --- | --- |
| Click twice in [your first app](first-app.md), wait for **Saved**, close the last window and reopen. | The same app ID and user account restore the saved number. |
| Change text in the [editor](editor.md), close the window and cancel the file chooser. Then save and close again. | Cancellation preserves the draft. A successful save allows the window to close. |
| Open a [second window](window.md) and close just that window. | The original window remains usable. Check focus separately from creation. |
| Launch the [package](distribution.md) after moving the complete bundle to a different directory. | The bundled host loads assets and any backend with the development server stopped. |

## Automate a remount check

In a disposable copy of the DOM template, use this as `src/main.ts`. The test checks that each mount installs exactly one event listener. Removing the cleanup line lets the first listener survive and makes the second test fail.

```ts
import { defineApp } from '@weber/runtime';

let hits = 0;
defineApp({
  mount(root) {
    root.textContent = 'Listener test';
    const onPing = () => { hits += 1; };
    window.addEventListener('demo-ping', onPing);
    return () => window.removeEventListener('demo-ping', onPing);
  },
  test() {
    hits = 0;
    window.dispatchEvent(new Event('demo-ping'));
    if (hits !== 1) throw new Error('Expected one listener, got ' + hits);
    return { hits };
  }
});
```

Run the **compiled** app from the project directory. Use a fresh log since the host appends events.

```bash
npm run build
log="$(mktemp)"
WEBER_APP_TEST=1 WEBER_TELEMETRY="$log" npm start
grep -E '"stage":"(application-test|failure|application-error)"' "$log"
```

1. The packaged bootstrap mounts the app and waits for two animation frames. It calls the synchronous `test()` hook, unmounts and mounts again, and calls `test()` a second time.
2. It compares the two results using `JSON.stringify`. Return a stable record. Exclude timestamps, random IDs and promises. Throw an error for an invalid result. Returning `{ passed: false }` twice can still satisfy the equality check.
3. Expect a clean exit and a log event with `data.stage` equal to `application-test`, `hits` equal to `1` and `remount` equal to `true`. On failure, inspect the error and `failure` records. A missing result needs investigation even if the window closed.

The host requests an automatic close after the test. Do a separate manual check of unsaved-change behavior. The test hook runs immediately after the second mount, so it cannot certify that an asynchronous load completed. See [runtime lifecycle](runtime.md) and [diagnostics](troubleshooting.md).

## Check changes to Weber

Run the following commands at the **Weber repository root**, outside your generated app. A fresh checkout needs the pinned dependencies prepared first. `--prepare-only` downloads and patches sources, installs the demo dependencies and builds the demo without compiling the Rust host. Skip it if [bootstrap](index.md) already completed for this revision.

```bash
bash scripts/bootstrap.sh --prepare-only
python3 scripts/check-servo-patches.py
cargo fmt --check --package weber-servo
cargo test --locked -p weber-ipc
cargo test --locked -p weber-servo
cargo clippy --locked --no-deps -- -D warnings
```

- The patch check replays the ordered patches against pristine files and compares the result with the build tree. Inspect `artifacts/preview-patches.json` after a successful run.
- The IPC crate tests message framing. The host tests include storage and window contracts. To isolate the module parser's scheduling tests, run `cargo test --locked -p weber-servo --test module_parsing`. These exercise the planner with synthetic module lists and CPU counts.
- For the Linux [Hyprland client](hyprland.md), run `node scripts/hyprland-client-test.mjs`. It uses temporary local sockets to check reconnects, split events, cancellation and timeouts. It requires permission to create sockets and does not operate a live compositor.

## Interpret the compatibility profile

`compatibility/profile.json` defines `weber-ui-2025-01-v1`, a fixed set of 17 Web Platform Test files and 15 mandatory scenarios. The 21 hashed files include test infrastructure and the license. The following command verifies the profile lock and fetches missing or mismatched inputs from the pinned WPT revision. It only prepares the tests.

```bash
node scripts/prepare-wpt.mjs
```

For the full profile, use a live Linux Wayland session with the Static Hermes build prerequisites, the default `target/debug` directory and local ports 5188 and 5189 available. This experimental workflow fetches and builds the additional engine. A JIT-only host cannot run the AOT checks.

```bash
bash scripts/bootstrap.sh --aot
node scripts/profile-smoke.mjs
```

Check the final exit status and `passed` in `artifacts/compatibility-profile.json`. The runner writes intermediate results to the same path. Inspect `cases` for both Servo and native AOT, `scenarios` for required app behavior, and `checks` for build, types, lint and format. A `NOT_RUN` check is incomplete. If the build fingerprint is stale, rebuild before reporting results.

A passing profile covers only the selected tests. Record the commit, host build information, platform, input method and results separately for hardware input, accessibility, other operating systems and performance measurements. Programmatic events cannot reproduce every physical keyboard or IME interaction.

See `src/application_bootstrap.js`, `sdk/runtime.ts`, `tests/module_parsing.rs`, `scripts/profile-smoke.mjs` and `docs/compatibility-target.md`.
