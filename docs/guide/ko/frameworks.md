# 프레임워크와 Vite

Weber는 Vite로 앱을 변환하고 Servo에서 화면을 그립니다. 어떤 프레임워크를 쓰더라도 앱이 제공받은 루트에 화면을 붙이고, 화면이 사라질 때 필요한 정리 함수를 돌려준다는 점은 같습니다.

## 프레임워크 선택하기

새 프로젝트라면 [CLI](cli.md)의 `init`에 템플릿 이름을 전달하세요. 생성기는 `sdk/defaults.json`의 버전을 사용합니다. 아래 표는 이 버전의 기본 설정입니다.

| 템플릿 | 렌더러 | Vite에서 `weber()`와 함께 쓰는 플러그인 | `check` |
| --- | --- | --- | --- |
| `dom` | DOM + TypeScript | 없음 | `tsc` |
| `solid` | Solid 1.9.9 | `weber()`가 `vite-plugin-solid`를 추가 | `tsc` |
| `react` | React 19.2.9 | `@vitejs/plugin-react` | `tsc` |
| `vue` | Vue 3.5.44 | `@vitejs/plugin-vue` | `vue-tsc` |
| `svelte` | Svelte 5.57.2 | `@sveltejs/vite-plugin-svelte` | `svelte-check --fail-on-warnings` |
| `angular` | Angular 21.2.25 | `@analogjs/vite-plugin-angular` | `ngc --noEmit` |

공통 개발 도구는 Vite 7.1.12와 TypeScript 5.9.3입니다. 기본 엔진은 SpiderMonkey JIT입니다. React, Vue, Svelte 또는 `@angular/core`를 의존성에 선언한 프로젝트는 실험적 `--aot` 빌드를 거부합니다.

검사기는 프로젝트의 `dependencies`와 `devDependencies`를 합쳐 `svelte-check`, `@angular/compiler-cli`, `vue-tsc`, 일반 TypeScript 순으로 선택합니다. Angular는 `tsconfig.app.json`이 있으면 우선 사용합니다. 사용하지 않는 검사 패키지를 함께 설치하면 예상과 다른 검사기가 실행될 수 있습니다.

## React 앱 연결하기

React 템플릿에서 `src/main.tsx`를 다음 코드로 바꿔 보세요. `mount`를 다시 호출할 때 [`defineApp`](runtime.md)이 이전 정리 함수를 실행하므로 루트가 중복되지 않습니다.

```tsx
import { createRoot } from 'react-dom/client';
import { defineApp } from '@weber/runtime';

defineApp({
  title: 'Hello React',
  mount(root) {
    const app = createRoot(root);
    app.render(<main>Hello Weber</main>);
    return () => app.unmount();
  },
});
```

다른 프레임워크도 같은 지점에서 정리합니다. Vue는 `app.mount(root)`와 `app.unmount()`를 짝지으세요. Svelte는 `mount(App, { target: root })`의 결과를 보관한 뒤 `unmount`에 전달합니다. Angular처럼 초기화가 비동기이면 정리 여부를 추적해서 늦게 생성된 인스턴스를 해제하세요. 구현 예시는 `examples/angular/src/main.ts`에 있습니다.

## Vite 플러그인

`@weber/sdk/vite`의 `weber(options = {})`는 비동기 함수입니다. Vite 플러그인 하나 또는 플러그인 배열로 이행하는 Promise를 반환합니다. Vite 설정에서는 다음과 같이 직접 전달할 수 있습니다.

```js
// vite.config.mjs
import react from '@vitejs/plugin-react';
import { weber } from '@weber/sdk/vite';

export default {
  plugins: [react(), weber()],
};
```

| 옵션 | 기본값과 효과 |
| --- | --- |
| `project?: string` | 프로젝트 디렉터리입니다. 생략하면 `WEBER_PROJECT_ROOT`, 이어서 현재 디렉터리를 사용합니다. |
| `engine?: 'web' \| 'aot'` | `WEBER_BUILD_ENGINE`, 이어서 `web`이 기본입니다. CLI가 단계별로 설정하므로 일반적으로 생략합니다. |
| `solid?: boolean` | `solid-js` 의존성을 자동 감지합니다. `true`는 Solid 처리를 요청합니다. `false`는 플러그인의 중복 생성을 막지만 설치된 Solid의 별칭과 중복 제거 설정은 유지합니다. |

`weber:bindings`는 `@weber/runtime`, `@weber/solid`, `@weber/dom`과 SDK의 브라우저 모듈을 연결합니다. UI 코드가 `node:fs` 같은 Node 내장 모듈을 가져오면 빌드를 중단합니다. [파일 API](files.md) 또는 [백엔드](backend.md)를 통해 해당 작업을 처리하세요.

CLI는 기존 설정에 `weber:bindings`가 없으면 추가합니다. 이미 `solid()`를 쓰는 웹 앱에서는 중복 변환을 피합니다. AOT에서는 별도 `solid()` 호출을 제거하고 `weber()`로 교체하세요.

## 개발용 mount()

`@weber/sdk/dev`의 `mount(): void`는 개발용 HTML에서 한 번 호출합니다. 아래 구조는 `dom` 템플릿이 이미 생성하므로 앱 코드에서 다시 호출할 필요가 없습니다.

```html
<div id="aot-dom-root"></div>
<script type="module">
  import './src/main.ts';
  import { mount } from '@weber/sdk/dev';
  mount();
</script>
```

먼저 진입 모듈에서 앱을 등록해야 합니다. `#aot-dom-root` 또는 `globalThis.WeberUserApp`이 없으면 `Weber application entry did not define an app` 오류를 던집니다. 패키지에서는 호스트가 HTML을 생성하고 `src/application_bootstrap.js`가 앱을 시작합니다. 개발 전용 HTML에만 있던 요소와 스타일은 패키지에서 사라지므로 공통 UI와 CSS는 진입 모듈에서 불러오세요.

## 개발과 빌드의 차이

- `dev`는 `127.0.0.1`의 TCP 서버를 사용하고 실제 포트를 터미널에 표시합니다. Vite HMR로 UI를 갱신합니다. 백엔드 변경 후에는 개발 명령을 다시 실행하세요. 백엔드를 쓰는 개발 환경에서는 HTTP를 유지하세요. 호스트가 HTTPS 백엔드 연결을 거부합니다.
- Vite의 `root`는 프로젝트 디렉터리와 같아야 합니다. 빌드에서는 `build.watch`와 Rollup의 사용자 지정 `input`·`output`을 지원하지 않습니다.
- SDK는 `base: '/'`와 IIFE 형식의 `web.js`를 지정합니다. 기본값은 `target: 'es2020'`, `minify: false`이며 두 값은 Vite 설정에서 바꿀 수 있습니다. 결과물은 [앱 매니페스트](config.md)에서 확인하세요.

구현은 `sdk/framework.mjs`, `sdk/vite.mjs`, `sdk/dev.ts`, `sdk/dev.mjs`, `sdk/project.mjs`, `sdk/build.mjs`에 있습니다.
