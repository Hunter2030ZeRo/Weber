# Hyprland와 패널

Hyprland에서 작업 공간이나 열린 창 목록을 보여 주려면 Bun 백엔드에서 `createHyprlandClient`를 사용하세요. 일반 창에서 먼저 연결을 확인하고, 화면 가장자리를 차지해야 할 때 패널로 실행합니다.

## 백엔드에 연결하기

다음 코드는 [Bun 백엔드](bun.md)의 메서드 두 개를 정의합니다. `@weber/sdk/hyprland`는 `node:net`을 사용하므로 UI 번들로 가져오면 빌드에 실패합니다.

```js
import { createHyprlandClient } from "@weber/sdk/hyprland";

const client = createHyprlandClient();
export default {
  desktop: (_, { signal }) => client.snapshot({ signal }),
  changes: (_, { signal, emit }) => client.watch(emit, { signal })
};
```

`createHyprlandClient(options?: HyprlandOptions)`는 다음 메서드를 가진 객체를 즉시 반환합니다. 생성할 때는 설정만 확인합니다. 실제 접속은 메서드를 호출할 때 일어납니다.

| 옵션 | 기본값 | 조건 |
| --- | --- | --- |
| `runtimeDir` | `XDG_RUNTIME_DIR` | Linux의 절대 경로 |
| `instance` | `HYPRLAND_INSTANCE_SIGNATURE` | 영문자, 숫자, `_`, `.`, `-`로 구성된 1~200자 |
| `timeoutMs` | 2,000 | 10~10,000 사이의 유한한 밀리초 값 |

## 조회, 구독, 포커스

- `snapshot({ signal }?) → Promise<HyprlandSnapshot>` — 모니터, 작업 공간, 창, 활성 창을 병렬 요청합니다. 읽기 실패는 Promise 거부로 전달됩니다. 네 응답의 시점은 조금씩 다를 수 있습니다.
- `watch(emit, { signal }) → Promise<void>` — 최초 연결과 이벤트 수신 시 전체 스냅샷을 전달합니다. `emit`은 동기 또는 비동기 함수입니다. 필수인 `AbortSignal`을 중단하면 감시가 종료됩니다.
- `focusWorkspace(id, { signal }?) → Promise<boolean>` — 1부터 2,147,483,647까지의 정수를 받습니다.
- `focusWindow(address, { signal }?) → Promise<boolean>` — `0x`로 시작하는 1~16자리 16진수 주소를 받습니다. 포커스 메서드는 잘못된 인수에 동기적으로 `TypeError`를 던집니다. 성공 응답은 `true`이며 실제 변경은 다음 스냅샷에서 확인합니다.

다음 UI 예제는 `mount`에서 구독을 시작하고 반환한 함수로 구독을 해제합니다. 위에서 등록한 `changes` 메서드를 사용합니다.

```ts
import { defineApp } from "@weber/runtime";
import { subscribe } from "@weber/sdk/backend";

defineApp({
  mount(root) {
    return subscribe<{ connected: boolean; activeAddress: string }>(
      "changes", null,
      state => {
        root.textContent = state.connected
          ? state.activeAddress || "No active window"
          : "Reconnecting…";
      },
      { onError: error => { root.textContent = error.message; } }
    );
  }
});
```

## 스냅샷과 제한

`HyprlandSnapshot`에는 `connected: boolean`, `error: string | null`, `truncated: boolean`, `activeAddress: string`과 다음 배열이 있습니다. 활성 창 주소를 얻지 못하면 빈 문자열입니다.

| 배열 | 항목 | 최대 개수 |
| --- | --- | --- |
| `monitors` | `id: number`, `name: string`, `activeWorkspace: number`, `focused: boolean` | 8 |
| `workspaces` | `id: number`, `name: string`, `monitor: string`, `windows: number` | 32 |
| `clients` | `address: string`, `title: string`, `class: string`, `workspace: number`, `pid: number` | 48 |

이름과 제목 등은 UTF-16 코드 단위 200개까지만 유지합니다. JSON 크기가 24 KiB를 넘으면 마지막 창부터 제외합니다. 개수나 크기 때문에 줄었을 때 `truncated`가 참입니다. 클라이언트 하나에서 동시에 처리할 수 있는 명령 요청은 16개, 각 응답은 1 MiB까지입니다.

감시는 이벤트를 약 60 ms 동안 모아서 다시 조회합니다. 연결이 끊어지면 `connected: false`와 빈 배열, 오류 설명을 보내고 100 ms에서 최대 3초까지 간격을 늘려 재접속합니다. 연결이 끊긴 동안에는 이전 목록으로 포커스를 요청하지 마세요.

## 패널 실행하기

[빠른 시작](index.md) 이후 저장소 루트에서 실행하세요. 이 단계에는 Bun과 `layer-shell`을 지원하는 Linux Wayland 환경이 필요합니다. `shell` 템플릿은 자체 백엔드를 포함하므로 위 예제로 교체하지 마세요.

```bash
cargo build --locked --features layer-shell
export WEBER_HOST="$PWD/target/debug/weber-servo"
node sdk/cli.mjs init ../weber-panel shell
cd ../weber-panel
npm install
npm run build
WEBER_PANEL_EDGE=left ./node_modules/.bin/weber panel dist
```

`WEBER_PANEL_EDGE`의 기본값은 `top`으로 높이 48을 예약합니다. `left`는 너비 64를 예약합니다. 패널은 JIT 전용 빌드가 필요하며 키보드 포커스를 받지 않습니다. 앱 백엔드 호출은 가능하지만 창 관리 등 일반 네이티브 API는 사용할 수 없습니다. 검색과 한글 입력은 별도의 일반 창에서 처리하세요.

구현은 `sdk/hyprland.mjs`, `sdk/hyprland.d.mts`, `src/platform/linux/layer.rs`에 있습니다.
