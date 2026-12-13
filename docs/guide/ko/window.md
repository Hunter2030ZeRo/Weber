# 창과 수명 주기

`@weber/sdk/window`로 같은 앱의 창을 하나 더 열고, 실제 창 상태를 확인하고, 닫기 전에 작업을 저장할 수 있습니다.

## 새 창 열기

사용자가 버튼을 눌렀을 때 `openWindow(options?: WindowOptions)`를 호출하세요. 새 창도 같은 진입점에서 시작하므로 초기화 코드에서 무조건 창을 열면 개수 제한에 걸릴 때까지 창이 생깁니다.

[첫 번째 앱](first-app.md)의 `src/main.ts`에서 아래 예제를 실행할 수 있습니다.

```ts
import { defineApp } from '@weber/runtime';
import { openWindow, setWindowTitle } from '@weber/sdk/window';

defineApp({
  mount(root) {
    const button = document.createElement('button');
    button.textContent = 'New window';
    button.onclick = async () => {
      button.disabled = true;
      try {
        const win = await openWindow({ width: 720, height: 480 });
        setWindowTitle('Notes #' + win.id, win.id);
      } catch (error) {
        console.error('Could not open window', error);
      } finally {
        button.disabled = false;
      }
    };
    root.append(button);
  }
});
```

`WindowOptions`의 모든 필드는 생략할 수 있습니다. 정의되지 않은 필드를 넘기면 호스트가 요청을 거절합니다.

| 필드 | 타입 | 기본값 | 의미 |
| --- | --- | --- | --- |
| `title` | `string` | `"Weber"` | 처음 표시할 제목입니다. 최대 1,024 UTF-8바이트이며 페이지 제목이 바뀌면 덮어쓸 수 있습니다. |
| `width`, `height` | `number` | `960`, `720` | 요청할 창 내부 크기입니다. 각각 64~8,192 사이의 정수이며 단위는 논리 픽셀입니다. |
| `decorations` | `boolean` | `true` | 데스크톱에 테두리와 제목 표시줄을 요청합니다. |
| `resizable` | `boolean` | `true` | 사용자가 창 크기를 조절할 수 있습니다. |

반환된 `Promise<WindowInfo>`는 네이티브 창이 `ready` 상태가 되면 이행됩니다. 이 시점에도 페이지가 로딩 중일 수 있고, 어느 창에 포커스를 줄지는 컴포지터가 결정합니다. SDK는 약 16ms마다 상태를 확인하고 5초가 지나면 닫기를 요청합니다. 생성에 실패하면 Promise가 거부됩니다. 새 창이 준비된 후에 기존 창을 닫으세요.

## 창 상태 읽기

`currentWindow(): WindowInfo`는 호출한 창을 반환합니다. `listWindows(): WindowInfo[]`는 같은 앱에서 열리는 중이거나 준비가 끝난 창을 반환하며 생성에 실패한 창은 제외합니다. 두 함수 모두 동기식입니다. 창 ID는 현재 실행 중에만 사용하세요.

| `WindowInfo` | 타입과 해석 |
| --- | --- |
| `id`, `state` | 양의 정수 ID와 `opening`, `ready`, `failed` 중 하나입니다. 나머지 필드는 모두 선택 사항입니다. |
| `title`, `error` | 문자열입니다. 생성 실패 시 `error`에 원인이 담길 수 있습니다. |
| `width`, `height`, `scaleFactor` | 숫자입니다. 창 내부의 **물리 픽셀** 수를 배율로 나누면 논리 크기의 근삿값이 됩니다. |
| `focused`, `maximized`, `fullscreen`, `resizable`, `decorations` | 데스크톱이 보고한 상태를 나타내는 불리언 값입니다. |
| `minimized`, `theme`, `display` | 각각 불리언, `dark` 또는 `light`, [DisplayInfo](system.md)입니다. 알 수 없을 때는 `null`일 수 있습니다. |

## 창 제어하기

아래 명령은 요청을 큐에 넣고 `void`를 반환합니다. `id: number`를 생략하면 현재 창에 적용됩니다. 데스크톱이 요청을 제한하거나 무시할 수 있으므로 다음 스냅샷을 보고 UI를 갱신하세요.

| 호출 | 동작 |
| --- | --- |
| `setWindowTitle(title: string, id?)` | 네이티브 창 제목을 바꿉니다. 생성할 때와 같은 길이 제한이 적용됩니다. |
| `resizeWindow(width: number, height: number, id?)` | 창을 열 때와 동일한 단위와 범위로 내부 크기를 요청합니다. |
| `setWindowMaximized(value: boolean, id?)` | 최대화하거나 최대화를 해제합니다. |
| `setWindowFullscreen(value: boolean, id?)` | 테두리 없는 전체 화면을 켜거나 끕니다. DOM 요소의 전체 화면 모드와는 독립적입니다. |
| `setWindowResizable(value: boolean, id?)` | 사용자의 크기 조절을 허용하거나 막습니다. |
| `setWindowDecorations(value: boolean, id?)` | 기본 창 테두리와 제목 표시줄을 켜거나 끕니다. |
| `minimizeWindow(id?)` | 최소화를 요청합니다. Wayland에서는 이 API로 최소화된 창을 복원하거나 최소화 여부를 확실하게 알 수 없습니다. |
| `requestWindowAttention(id?)` | 데스크톱에 해당 창을 강조해 달라고 요청합니다. 포커스가 이동하지 않을 수 있습니다. |
| `closeWindow(id?)` | 대상 창에 닫기를 요청합니다. 대상 창의 핸들러가 거부할 수 있습니다. 마지막으로 실행 중인 창을 닫으면 앱도 종료됩니다. |

### 직접 만든 제목 표시줄과 크기 조절 핸들

`beginWindowDrag(): void`와 `beginWindowResize(direction: ResizeDirection): void`는 포커스를 가진 현재 창에서 작동합니다. 실제 마우스 왼쪽 버튼을 누른 직후 호출하세요. `click` 이벤트가 발생할 때는 이미 버튼을 놓은 상태입니다.

```ts
import { beginWindowDrag, beginWindowResize } from '@weber/sdk/window';

document.querySelector<HTMLElement>('#titlebar')?.addEventListener('pointerdown', event => {
  if (event.button === 0) beginWindowDrag();
});
document.querySelector<HTMLElement>('#corner')?.addEventListener('pointerdown', event => {
  if (event.button === 0) beginWindowResize('south-east');
});
```

`ResizeDirection`에는 `north`, `south`, `east`, `west`, `north-east`, `north-west`, `south-east`, `south-west` 중 하나를 씁니다. 창 이동 영역과 크기 조절 영역이 겹치지 않도록 배치하세요.

## 상태 변화 구독하기

`onWindowsChanged(listener: (snapshot: WindowSnapshot) => void): () => void`는 읽기 전용 초기 스냅샷을 보내고 이후 변경을 모아서 전달합니다. 크기 조절 도중의 값이나 잠깐 떴다가 사라진 창은 생략될 수 있습니다. 각 스냅샷에는 숫자 `revision`, 창 배열 `windows`, [시스템 정보](system.md)인 `system`이 들어 있습니다.

```ts
import { currentWindow, onWindowsChanged } from '@weber/sdk/window';

const id = currentWindow().id;
const stop = onWindowsChanged(({ windows }) => {
  const here = windows.find(win => win.id === id);
  document.body.classList.toggle('inactive', here?.focused === false);
});
window.addEventListener('pagehide', stop, { once: true });
```

컴포넌트를 제거할 때는 반환된 함수를 호출하세요. 한 문서에서 `onSystemChanged` 구독까지 합쳐 64개를 등록할 수 있습니다. 창을 닫거나 다른 문서로 이동하면 네이티브 구독도 끝납니다.

## 닫기 전 저장하기

`onCloseRequested(handler: () => boolean | Promise<boolean>): () => void`는 데스크톱과 SDK 양쪽의 닫기 요청을 처리합니다. 명시적으로 `true`를 반환할 때만 창이 닫힙니다. `false`를 반환하거나 예외가 발생하거나 Promise가 거부되면 창이 유지됩니다. 결정을 기다리는 동안 반복해서 들어온 닫기 요청은 하나로 합칩니다.

```ts
import { onCloseRequested } from '@weber/sdk/window';
import { saveTextFile } from '@weber/sdk/files';

const editor = document.createElement('textarea');
document.body.append(editor);
let dirty = false;
editor.oninput = () => { dirty = true; };

const release = onCloseRequested(async () => {
  if (!dirty) return true;
  const draft = editor.value;
  try {
    const saved = await saveTextFile(draft, 'draft.txt');
    return saved !== null && editor.value === draft;
  } catch (error) {
    console.error('Save failed', error);
    return false;
  }
});
window.addEventListener('pagehide', release, { once: true });
```

전체 앱 코드는 [닫기 전 저장하기](editor.md)에서 확인할 수 있습니다. 창마다 핸들러를 하나만 등록할 수 있고, 반환된 함수를 호출하면 해제됩니다. 예제에서는 저장 도중 내용이 바뀌어도 창을 유지합니다. [파일 선택기](files.md)는 포커스가 필요하므로 백그라운드 창을 닫으려 할 때는 사용자가 해당 창으로 돌아오도록 안내해야 할 수 있습니다.

## 오류와 저수준 호출

- 호스트 하나에서 열리는 중이거나 준비된 창은 최대 16개입니다. 명령을 한꺼번에 보내면 64칸짜리 네이티브 큐가 찰 수 있습니다. 잘못된 ID나 인수, 가득 찬 큐 때문에 동기 호출이 `NativeError`를 던질 수 있습니다.
- `nativeRequest(value: Record<string, unknown>): any`는 SDK 모듈이 사용하는 동기식 브리지입니다. 예를 들어 `currentWindow()`는 내부에서 `{ op: 'info' }`를 보냅니다. 앱에서는 타입이 지정된 함수를 권장합니다. 일반 브라우저 탭에는 Weber 브리지가 없어 `Native window API unavailable` 오류가 발생할 수 있습니다.

관련 코드는 `sdk/window.ts`, `src/native.rs`, `src/host.rs`에서 확인할 수 있습니다.
