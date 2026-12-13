# Bun 백엔드

문자열의 UTF-8 바이트 수를 세는 앱을 만들어 봅니다. 화면에서 입력을 받고, Bun 메서드가 `node:buffer`로 크기를 계산하면 창에 결과가 표시됩니다. 백엔드용 HTTP 서버나 포트를 따로 열 필요가 없습니다.

## 프로젝트 만들기

Weber 빌드 준비를 마친 저장소 루트에서 시작하세요. 빌드할 컴퓨터에는 Bun이 필요합니다. `dom`은 기본 TypeScript UI를 만들고 `--backend bun`은 예제 백엔드를 추가하고 `weber.json`에 등록합니다.

```bash
node sdk/cli.mjs init ../text-meter dom --backend bun
cd ../text-meter
npm install
```

기존 앱이라면 `weber.json`의 최상위에 `"backend": "backend/main.mjs"`를 추가하세요. 경로는 프로젝트 루트 기준입니다. 별도의 `node` 템플릿도 Bun을 사용하며 UI는 Solid입니다.

## 메서드 내보내기

`backend/main.mjs`를 다음 내용으로 바꾸세요. `node:` 모듈은 이 파일처럼 백엔드에서 가져오세요. Weber의 Vite 플러그인은 UI 코드에서 해당 모듈을 가져오면 빌드를 중단합니다.

```js
import { Buffer } from 'node:buffer';

export default {
  'text.measure'(params) {
    const text = params?.text;
    if (typeof text !== 'string' || text.length > 1000) {
      throw new TypeError('Expected a short string');
    }
    return { bytes: Buffer.byteLength(text, 'utf8') };
  },
};
```

실행기는 기본 내보내기 객체를 한 번 로드하고, 그 객체에 직접 정의된 함수를 키로 찾아 JSON 입력을 넘긴 뒤 반환값을 기다립니다. 반환값이 없으면 `null`을 보냅니다. 예외는 `name`과 `message`로 전달됩니다. UI에서 이미 검증했더라도 백엔드에서 각 인수를 다시 확인하세요.

## 화면 연결하기

`src/main.ts`를 다음 코드로 바꾸세요. 마운트 함수는 동기적으로 끝나고 사용자가 버튼을 누르면 비동기 작업을 시작합니다.

```ts
import { defineApp } from '@weber/runtime';
import { invoke } from '@weber/sdk/backend';

defineApp({
  title: 'Text meter',
  mount(root) {
    const input = document.createElement('input');
    input.value = 'Weber';
    input.setAttribute('aria-label', 'Text');
    const button = document.createElement('button');
    button.textContent = 'Measure';
    const output = document.createElement('p');
    output.setAttribute('role', 'status');
    root.append(input, button, output);

    button.onclick = async () => {
      button.disabled = true;
      try {
        const result = await invoke<{ bytes: number }>(
          'text.measure', { text: input.value }
        );
        output.textContent = result.bytes + ' bytes';
      } catch (error) {
        output.textContent = error instanceof Error ? error.message : String(error);
      } finally {
        button.disabled = false;
      }
    };
  },
});
```

`npm run dev`로 실행하고 **Measure**를 누르세요. `Weber`는 `5 bytes`, `웨버`는 `6 bytes`가 나옵니다. 영문자 1,001개를 붙여 넣으면 `Expected a short string`이 표시됩니다. 백엔드를 수정한 뒤에는 개발 세션을 종료하고 다시 실행하세요. Vite가 즉시 갱신하는 대상은 UI입니다.

## 여러 결과 보내기

진행 상황을 알리려면 같은 기본 내보내기 객체에 메서드를 추가하세요. 다음 예제는 세 번 값을 보내고 끝납니다. 두 번째 인수에서 `AbortSignal`과 비동기 `emit` 함수를 받습니다. 취소 가능한 대기를 위해 `node:timers/promises`의 `setTimeout`을 사용합니다.

```js
import { setTimeout as delay } from 'node:timers/promises';

export default {
  // Keep 'text.measure' here if the UI still calls it.
  async progress(_params, { signal, emit }) {
    for (let step = 1; step <= 3; step++) {
      await delay(250, undefined, { signal });
      await emit(step);
    }
  },
};
```

파일에 기본 내보내기가 **하나**만 있도록 기존 객체에 메서드를 합치세요. 이벤트는 `subscribe`로 받습니다. UI의 `mount`에서 출력 요소를 만든 뒤 마지막에 `return showProgress(output)`을 추가하면 화면이 해제될 때 Weber가 구독도 정리합니다.

```ts
import { subscribe } from '@weber/sdk/backend';

function showProgress(output: HTMLElement) {
  return subscribe<number>('progress', null, step => {
    output.textContent = step + ' / 3';
  }, {
    onEnd: () => { output.textContent = 'Done'; },
    onError: error => { output.textContent = error.message; },
  });
}
```

`emit`은 구독에서만 사용할 수 있습니다. `await`으로 전송 순서를 지켜도 UI가 그리기를 마칠 때까지 기다려 주지는 않습니다. 이벤트는 작게 유지하고 전송 빈도를 조절하세요. 취소에는 메서드의 협조가 필요합니다. 동기 루프에서는 실행권을 돌려줄 때까지 취소를 감지할 수 없습니다.

## 빌드와 문제 해결

```bash
npm run check
npm run build
npm start
```

- **타입 검사** — 생성된 TypeScript 설정은 `src`를 검사합니다. TypeScript 백엔드라면 별도 설정 파일과 Bun 또는 Node 타입을 준비하세요.
- **빌드** — `WEBER_BUN`으로 `bun` 실행 경로를 바꿀 수 있습니다. 개발과 빌드 시 모두 `bun build --compile`을 실행합니다. 실행 파일에는 Bun과 정적으로 번들한 코드가 들어갑니다. 동적 가져오기, 네이티브 애드온, 데이터 파일은 최종 패키지에서 확인하세요. 테스트 앱을 닫고 `npm run package`로 패키지를 만들 수 있습니다.
- **시작** — 5초 안에 준비 응답을 보내도록 모듈 초기화를 짧게 유지하세요. 개발 시 기본 `http://127.0.0.1` 주소를 사용해야 합니다. 작업 디렉터리와 `WEBER_APP_DIR`은 개발 중엔 프로젝트, 빌드 후엔 백엔드 실행 파일이 있는 디렉터리를 가리킵니다.
- **진단** — 일반 콘솔 메서드는 표준 오류로 출력합니다. 표준 출력에 직접 쓰면 프로토콜이 깨질 수 있습니다. 백엔드가 종료되면 표준 오류를 확인한 뒤 앱을 재시작하세요. 백엔드는 네이티브 앱 권한으로 동작하므로 신뢰하는 코드만 로드하고 필요한 기능만 메서드로 공개하세요.

[API 레퍼런스](backend.md)와 [IPC 제한](ipc.md)도 참고하세요. 관련 구현은 `sdk/backend-runner.mjs`, `sdk/backend-build.mjs`, `sdk/dev.mjs`입니다.
