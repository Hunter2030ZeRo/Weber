# 첫 번째 앱

버튼을 누르면 숫자가 올라가고, 창을 닫고 다시 열어도 마지막으로 저장한 숫자가 남는 앱을 만듭니다.

## 프로젝트 만들기

[빠른 시작](index.md)을 마친 `Weber` 저장소 루트에서 실행하세요. `dom` 템플릿은 별도 UI 프레임워크 없이 TypeScript와 DOM으로 화면을 만듭니다. `../hello-weber`는 아직 없는 경로여야 합니다.

```bash
node sdk/cli.mjs init ../hello-weber dom
cd ../hello-weber
npm install
npm run dev
```

기본 예제의 **Notes** 창에서 글자를 입력하고 **Add**를 누르면 목록에 한 줄이 추가됩니다. 이제 창을 닫으세요. 개발 서버가 종료되면 다음 두 파일을 바꿉니다.

## 앱에 고유한 이름 붙이기

`weber.json` 전체를 아래 내용으로 바꾸세요. 기본 템플릿의 ID를 그대로 두면 같은 ID를 사용하는 다른 예제와 저장소를 공유할 수 있습니다.

```json
{
  "schemaVersion": 1,
  "id": "dev.example.hello-weber",
  "name": "Hello Weber",
  "version": "0.1.0",
  "entry": "src/main.ts"
}
```

## 버튼과 저장소 연결하기

`src/main.ts` 전체를 교체하세요. 값을 불러올 때와 기록할 때 버튼을 잠시 잠급니다. 쓰기가 성공한 다음에만 숫자를 바꾸므로 화면에 보이는 숫자와 저장된 값이 어긋나지 않습니다.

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

`defineApp`이 앱을 등록하면 Weber가 `mount(root)`를 호출합니다. 저장된 값이 없는 첫 실행에서 `getValue`는 `null`을 반환하므로 버튼에 0이 표시됩니다. 마지막에 반환한 함수는 화면을 해제할 때 이벤트를 정리합니다.

## 다시 실행해 확인하기

```bash
npm run check
npm run dev
```

두 번 클릭한 뒤 **Clicks: 2**와 **Saved**가 보이면 창을 닫으세요. 다음 명령으로 개발 서버 없이 실행할 앱을 만듭니다.

```bash
npm run build
npm start
```

같은 사용자 계정과 앱 ID에서 **Clicks: 2**가 다시 보이면 성공입니다. `dist/`에는 호스트가 읽을 파일이 들어 있습니다. 다른 컴퓨터에 전달하려면 [런타임까지 묶어 배포](distribution.md)하세요.

> **여러 창을 동시에 열 때**
>
> 이 예제는 창 하나를 전제로 합니다. 두 창이 같은 값을 읽고 각각 1을 더하면 한 번의 증가가 사라질 수 있습니다. 여러 창이 공유하는 카운터는 [백엔드](bun.md)에서 증가 작업을 한 번에 처리하세요.

이제 [프로젝트 구조](project.md)에서 파일별 역할을 확인하거나 [저장과 창 닫기](editor.md)로 넘어가세요.
