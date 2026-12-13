# 저장과 창 닫기

편집한 메모를 저장할 때까지 창 닫기를 미뤄 봅니다. 파일 대화 상자에서 취소하면 글을 그대로 남기고 편집을 계속할 수 있습니다.

## 동작 정하기

| 닫기 요청 시점 | 처리 | 결과 |
| --- | --- | --- |
| 편집 전 또는 저장 직후 | `true` 반환 | 바로 닫기 |
| 변경 사항 있음 | 저장 대화 상자를 열고 기다림 | 저장이 끝나면 닫기 |
| 사용자가 취소함 | `null`을 확인하고 `false` 반환 | 편집 유지 |
| 저장 중 다시 요청하거나 오류 발생 | `false` 반환 | 중복 저장 방지 또는 재시도 |

## 전체 예제

[첫 번째 앱](first-app.md)의 `src/main.ts`를 교체하세요. `saveTextFile`은 저장 위치를 사용자가 고르게 합니다. 저장하는 동안 입력을 막아 늦게 입력한 내용이 유실되지 않도록 합니다.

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

## 직접 확인하기

`npm run dev`로 실행해 글을 쓴 뒤 창 닫기를 누르세요. 저장 대화 상자에서 취소하면 같은 글이 남아야 합니다. 다시 닫고 저장한 뒤 UTF-8 편집기로 파일을 열어 내용을 확인하세요. 저장 직후에는 수정 없이 닫아도 대화 상자가 다시 열리지 않습니다.

예제는 기존 파일의 경로를 보관하지 않습니다. 저장할 때마다 새 대화 상자가 열리며, 앱을 다시 켜면 빈 메모로 시작합니다. 자동 복구가 필요하다면 [앱 저장소](storage.md)에 초안을 별도로 기록하세요.

창마다 닫기 처리기는 하나만 등록할 수 있습니다. 여러 탭이 있다면 처리기 하나에서 저장 여부를 모두 확인하세요. 자세한 제한은 [창 관리](window.md)와 [텍스트 파일](files.md)을 참고하세요.
