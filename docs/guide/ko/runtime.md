# 앱 시작과 수명 주기

`defineApp`은 창에 표시할 화면을 등록합니다. Weber는 화면이 필요할 때 `mount`를 호출하고, 같은 앱을 다시 마운트하기 전에 이전 화면을 정리합니다.

## defineApp(options)

`@weber/runtime`에서 가져옵니다. 인수는 `ApplicationOptions` 하나이며 등록된 앱 객체를 동기적으로 반환합니다.

```ts
import { defineApp, type ApplicationOptions } from "@weber/runtime";

const options: ApplicationOptions = {
  title: "Hello",
  mount(root) {
    const output = document.createElement("output");
    output.id = "greeting";
    output.textContent = "Hello, Weber";
    root.append(output);
    return () => output.remove();
  },
  test() {
    const text = document.getElementById("greeting")?.textContent;
    if (text !== "Hello, Weber") throw new Error("Missing greeting");
    return { passed: true, text };
  }
};

export const app = defineApp(options);
```

| 속성 | 필수 여부 | 동작 |
| --- | --- | --- |
| `mount(root: HTMLElement)` | 필수 | UI를 동기적으로 만들고 `void` 또는 인수 없는 정리 함수를 반환합니다. |
| `title: string` | 선택 | 비어 있지 않으면 매번 마운트 직전에 `document.title`로 설정합니다. |
| `test(): Record<string, unknown>` | 선택 | 테스트가 실행되면 동기적으로 결과 객체를 반환합니다. 실패는 예외로 알립니다. |

`mount`가 함수가 아니면 등록 시 `TypeError`가 발생합니다. 성공하면 객체를 `globalThis.WeberUserApp`에 할당합니다. 한 진입점에서 한 번만 등록하세요. 다시 정의하면 전역 참조를 교체하며 기존 앱의 정리 함수는 호출하지 않습니다.

## 반환된 앱 객체

- `app.mount(root): void` — 기존 화면을 먼저 해제합니다. 대상의 `nodeType`이 1이 아니거나 대상이 없으면 `TypeError`가 발생합니다. 따라서 잘못된 대상에 재마운트해도 이전 화면은 이미 사라져 있습니다.
- `app.unmount(): void` — 정리 함수를 호출하고 `finally`에서 루트의 모든 자식을 비웁니다. 정리 함수가 던진 예외는 호출자에게 전달됩니다. 전용 루트를 사용하세요.
- `app.test(): Record<string, unknown>` — 등록한 `test`를 호출합니다. 생략하고 호출하면 `This application has no test entry`가 발생합니다. [테스트 방법](testing.md)을 참고하세요.

개발 시에는 생성된 [HTML과 mount()](frameworks.md)가, 빌드 후에는 `src/application_bootstrap.js`가 마운트를 담당합니다. 앱 진입점에서 별도로 호출할 필요가 없습니다.

## 비동기 작업 정리하기

`async mount`는 Promise를 반환하므로 정리 함수가 등록되지 않습니다. 동기 함수에서 작업을 시작하고, 구독 해제나 취소를 담당할 함수를 바로 반환하세요. 다음은 창 개수를 표시하는 독립 예제입니다.

```ts
import { defineApp } from "@weber/runtime";
import { onWindowsChanged } from "@weber/sdk/window";

defineApp({
  mount(root) {
    return onWindowsChanged(({ windows }) => {
      root.textContent = "Windows: " + windows.length;
    });
  }
});
```

화면 해제와 운영체제의 창 닫기는 서로 다른 시점입니다. 창이 닫힐 때 완료되어야 하는 저장 작업은 [닫기 처리기](editor.md)에서 기다리세요.

## defineSolidApp(component, options?)

Solid 템플릿의 `src/main.tsx`에 사용합니다. `component`는 인수가 없고 `JSX.Element`를 반환하는 함수입니다. 두 번째 인수는 `Omit<ApplicationOptions, "mount">`이며 기본값은 빈 객체입니다.

```tsx
import { createSignal } from "solid-js";
import { defineSolidApp } from "@weber/solid";

function Counter() {
  const [count, setCount] = createSignal(0);
  return <button onClick={() => setCount(n => n + 1)}>{count()}</button>;
}

defineSolidApp(Counter, { title: "Counter" });
```

어댑터가 Solid의 렌더 함수를 호출하고 그 반환값을 정리 함수로 연결합니다. 반환된 앱은 `defineApp`과 같은 `mount`, `unmount`, `test`를 제공합니다. 직접 렌더러를 연결할 때는 [프레임워크 가이드](frameworks.md)를 참고하세요.

구현은 `sdk/runtime.ts`, `sdk/solid.ts`, `sdk/dev.ts`에서 확인할 수 있습니다.
