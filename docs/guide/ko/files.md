# 텍스트 파일

`@weber/sdk/files`로 사용자가 고른 로컬 UTF-8 문서를 열거나 사본을 저장할 수 있습니다. 데스크톱이 파일 선택기를 띄우고 Rust 호스트가 파일을 읽고 씁니다. Bun 백엔드는 없어도 됩니다.

## 열고 사본 저장하기

**포커스가 있는 네이티브 창**에서 요청을 시작하세요. 요청한 뒤에는 파일 선택기로 포커스가 옮겨가도 됩니다. 아래 예제는 사용자가 열기를 취소해도 편집 중인 내용을 유지합니다.

[첫 번째 앱](first-app.md)의 `src/main.ts`에서 아래 예제를 실행할 수 있습니다.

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

새 문서를 성공적으로 열면 기존 초안이 바뀝니다. 저장하지 않은 변경 사항이 있는 편집기라면 교체 전에 사용자의 의사를 확인하고, 창을 닫을 때는 [onCloseRequested](window.md)로 처리하세요.

## openTextFile(options?)

`openTextFile(options?: FileOptions): Promise<TextFile | null>`는 파일 하나를 고르는 창을 엽니다. `TextFile`에는 표시 이름인 `name: string`과 읽은 내용인 `text: string`이 들어 있습니다. 선택기에서 취소하면 `null`, 빈 파일을 열면 `text: ''`인 객체를 반환합니다.

Linux에서는 선택기가 로컬 파일 URI 하나를 반환해야 합니다. 호스트는 **262,144바이트(256KiB)** 이하의 일반 파일을 받습니다. 잘못된 UTF-8, 크기 초과, 경로의 마지막 요소가 심벌릭 링크인 경우 요청을 거부합니다. 다른 문자 인코딩을 추측해 변환하지 않습니다.

## saveTextFile(text, name?, options?)

`saveTextFile(text: string, name?: string, options?: FileOptions): Promise<SavedFile | null>`는 호출할 때마다 사용자에게 저장 위치를 묻습니다. 실제로 선택한 이름은 제안한 이름과 다를 수 있습니다. `SavedFile`에는 `name: string`만 들어 있습니다. 두 함수 모두 경로나 재사용할 수 있는 파일 핸들을 반환하지 않습니다.

| 인수 | 규칙 | 위반 시 오류 |
| --- | --- | --- |
| `text` | 최대 262,144 UTF-8바이트의 문자열입니다. 한글 등은 `new TextEncoder().encode(text).byteLength`로 확인하세요. | `RangeError` |
| `name` | 기본값은 `note.txt`입니다. 경로를 제외한 이름만 1~255 UTF-8바이트로 지정하세요. 슬래시, 역슬래시, NUL을 포함하거나 `.`, `..`를 이름으로 쓸 수 없습니다. | `TypeError` |
| `options` | 두 함수 모두 `FileOptions`에 선택적으로 `signal: AbortSignal`을 받습니다. 기본 이름을 유지하려면 두 번째 인수에 `undefined`를 넘기세요. | 중단 시 `AbortError` |

Linux에서는 저장할 디렉터리에 임시 파일을 쓰고 동기화합니다. 기존 일반 파일이 있다면 권한을 유지하고, 임시 파일의 이름을 바꿔 대상 파일을 교체합니다. 교체가 이미 시작됐다면 취소해도 되돌릴 수 없습니다. 다른 프로그램의 편집 여부는 감지하지 않습니다.

## 취소와 시간 제한

사용자가 선택기를 닫는 경우(`null`)와 앱이 요청을 중단하는 경우(Promise 거부)를 구분하세요. 이미 중단된 신호를 넘기면 선택기가 열리지 않습니다. 요청마다 새 컨트롤러를 만드세요.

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

Linux에서는 D-Bus를 통해 XDG 데스크톱 포털을 사용합니다. 모든 창을 합쳐 최대 4개의 미완료 요청을 유지하고 작업 스레드 하나가 순서대로 처리합니다. 활성 선택기의 제한 시간은 120초이며 SDK는 큐 대기 시간을 포함해 125초까지 기다립니다. 요청한 창을 닫거나 다른 문서로 이동하면 남은 요청이 취소됩니다.

선택기가 뜨지 않으면 포커스와 데스크톱 포털을 먼저 확인하세요. `File request limit reached`는 앞선 요청들이 아직 끝나지 않았다는 의미입니다. 저장 대기 시간이 지나면 다시 시도하기 전에 대상 파일을 확인하세요. 대화상자 없이 초안을 자동 저장하려면 [앱 저장소](storage.md)를 사용하세요.

관련 코드는 `sdk/files.ts`, `src/files.rs`, `src/native.rs`, `src/platform/linux/files.rs`에서 확인할 수 있습니다.
