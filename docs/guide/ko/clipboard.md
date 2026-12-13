# 텍스트 클립보드

앱의 복사·붙여넣기 버튼에는 `@weber/sdk/clipboard`를 사용합니다. 두 작업 모두 호출하는 네이티브 창에 키보드 포커스가 있어야 합니다. 백그라운드 창 안의 입력란에만 포커스가 있어서는 동작하지 않습니다.

## 복사하고 내용 미리 보기

사용자가 요청하면 작업을 시작하고 그 결과를 표시하세요. 클립보드에 마크업이 들어 있어도 글자 그대로 보이도록 `textContent`를 사용합니다.

[첫 번째 앱](first-app.md)의 `src/main.ts`에서 아래 예제를 실행할 수 있습니다.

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

`readText(): Promise<string>`는 시스템 클립보드의 텍스트를 읽습니다. Wayland에서 선택된 데이터가 없으면 `''`를 반환합니다. 이미지만 있는 경우처럼 지원하지 않는 형식만 제공되면 Promise가 거부됩니다. 모든 읽기 오류를 빈 클립보드로 처리하지 마세요.

Linux 구현은 `text/plain;charset=utf-8`, `UTF8_STRING`, `text/plain` 순으로 형식을 찾습니다. 읽은 데이터는 UTF-8로 해석할 수 있어야 하며 **256KiB(262,144바이트)** 이하여야 합니다. 한도를 넘으면 일부만 잘라서 반환하지 않고 요청이 실패합니다.

## writeText(text)

`writeText(text: string): Promise<void>`는 일반 텍스트를 클립보드에 제공합니다. 빈 문자열도 유효합니다. 문자열이 아니거나 NUL 문자를 포함하면 `TypeError`로, 262,144 UTF-8바이트를 초과하면 `RangeError`로 Promise가 거부됩니다. 용량은 `new TextEncoder().encode(text).byteLength`로 확인할 수 있습니다.

> **Wayland 클립보드의 수명**
>
> Promise가 이행되면 컴포지터에 전송 요청을 보낸 상태입니다. 붙여넣는 앱은 나중에 실제 데이터를 요청할 수 있습니다. Weber는 실행 중이고 해당 선택을 소유하는 동안 데이터를 제공합니다. 별도의 서비스가 내용을 보관하지 않으면 앱 종료 시 사라질 수 있습니다.

## 요청 실패 진단하기

| 증상 | 확인할 사항 |
| --- | --- |
| `Clipboard requires the calling window to have focus` | 호출한 창으로 돌아가서 버튼이나 키보드 명령으로 다시 시도하세요. [currentWindow](window.md)로 상태를 확인할 수 있습니다. |
| `Clipboard has no supported text format` | 원본 앱에서 일반 텍스트를 복사하도록 안내하세요. |
| `Clipboard request limit reached` | Linux 서비스는 모든 창과 브라우저의 클립보드 작업을 합쳐 최대 16개의 미완료 요청을 받습니다. 중복 제출을 막으세요. |
| 시간 초과 | Wayland 전송 제한 시간은 3초입니다. SDK는 10초 후 대기를 멈춥니다. 이미 제출한 쓰기는 나중에 완료될 수 있습니다. |
| `Clipboard API unavailable` | 설치한 런타임이 `clipboardProtocol 1`을 지원하는지 확인하세요. 일반 브라우저 탭에서는 네이티브 브리지를 사용할 수 없습니다. |

두 함수 모두 `AbortSignal` 인수를 받지 않습니다. 창을 닫거나 다른 문서로 이동하면 대기 중인 결과가 폐기됩니다. 앱을 다시 열어도 초안이 남아 있어야 한다면 [앱 저장소](storage.md)를 사용하세요.

관련 코드는 `sdk/clipboard.ts`, `src/native.rs`, `src/platform/linux/clipboard.rs`, `src/platform/linux/clipboard_wayland.rs`에서 확인할 수 있습니다.
