# 앱 저장소

`@weber/sdk/storage`는 앱을 다시 열어도 유지해야 하는 설정과 작은 JSON 문서를 저장합니다. 같은 호스트에서 열린 창은 저장소를 공유하므로 한 창에서 저장한 초안을 다른 창에서 읽을 수 있습니다.

## 설정 불러오기

시작할 때 값을 읽고 형식을 확인한 뒤 사용자가 설정을 바꾸면 저장합니다. 아래 예제는 설정이 없거나 형식이 잘못되었을 때 밝은 테마로 시작합니다.

[첫 번째 앱](first-app.md)의 `src/main.ts`에서 아래 예제를 실행할 수 있습니다.

```ts
import { defineApp } from '@weber/runtime';
import { getValue, setValue } from '@weber/sdk/storage';

defineApp({
  mount(root) {
    const style = document.createElement('style');
    style.textContent = ':root[data-theme="dark"] { color-scheme: dark; }';
    root.append(style);
    async function setupTheme() {
      const saved = await getValue('theme');
      const page = document.documentElement;
      page.dataset.theme = saved === 'dark' ? 'dark' : 'light';

      const button = document.createElement('button');
      button.textContent = 'Current theme: ' + page.dataset.theme;
      button.onclick = async () => {
        button.disabled = true;
        try {
          const next = page.dataset.theme === 'dark' ? 'light' : 'dark';
          await setValue('theme', next);
          page.dataset.theme = next;
          button.textContent = 'Current theme: ' + next;
        } catch (error) {
          console.error('Theme was not saved', error);
        } finally {
          button.disabled = false;
        }
      };
      root.append(button);
    }
    setupTheme().catch(console.error);
  }
});
```

CSS에서 `:root[data-theme="dark"]` 같은 선택자로 테마별 스타일을 지정하세요. 이 예제는 쓰기에 성공한 후에만 속성을 변경합니다.

## 읽기·쓰기·삭제

`StorageArea`에는 환경설정용 `'config'`와 앱 콘텐츠용 `'data'`가 있습니다. 기본값은 `'config'`입니다. 두 영역에서 같은 키를 써도 값은 독립적입니다.

| 메서드 | Promise 결과 |
| --- | --- |
| `getValue<T extends StorageValue = StorageValue>(key: string, area?: StorageArea)` | `T` 또는 `null`입니다. 제네릭은 컴파일 단계에서만 타입을 지정합니다. 이전 버전에서 저장한 값은 읽을 때 형식을 확인하세요. |
| `setValue(key: string, value: StorageValue, area?: StorageArea)` | 값을 추가하거나 통째로 교체하면 `void`로 완료됩니다. 객체의 속성을 병합하지 않습니다. |
| `removeValue(key: string, area?: StorageArea)` | 키를 삭제하면 `true`, 원래 없었으면 `false`입니다. |
| `listKeys(area?: StorageArea)` | 해당 영역의 키 목록을 `string[]`로 반환합니다. |
| `getAppPaths()` | 문자열 필드 `config`, `data`, `cache`가 있는 `AppPaths`입니다. 경로를 조회해도 디렉터리가 생성되지는 않습니다. |

키가 없을 때와 `null`을 직접 저장했을 때 모두 `null`이 반환됩니다. 구분해야 한다면 `{ value: null }` 같은 객체로 감싸서 저장하거나 키 목록을 확인하세요.

```ts
import { getValue, listKeys, removeValue, setValue } from '@weber/sdk/storage';

async function inspectDraft() {
  await setValue('demo.draft', null, 'data');
  console.log(await getValue('demo.draft', 'data')); // null
  console.log((await listKeys('data')).includes('demo.draft')); // true
  console.log(await removeValue('demo.draft', 'data')); // true
  console.log(await removeValue('demo.draft', 'data')); // false
}
inspectDraft().catch(console.error);
```

## 키·값 규칙과 용량 제한

| 항목 | 허용 값 또는 한도 |
| --- | --- |
| 키 | 영문자, 숫자, `.`, `_`, `-`로 구성된 1~96자입니다. 예를 들어 `editor.font-size`를 사용할 수 있습니다. |
| `StorageValue` | `null`, 불리언, 유한한 숫자, 문자열, 이 값들로 구성된 배열과 문자열 키를 가진 객체입니다. 중첩할 수 있습니다. |
| 값 하나 | JSON 인코딩 후 최대 1MiB(1,048,576바이트)입니다. 따옴표와 이스케이프 문자도 포함합니다. |
| 영역 하나 | 최대 128개 키, 직렬화한 저장소 전체가 최대 16MiB(16,777,216바이트)입니다. 키와 구두점까지 포함합니다. |
| 공유 작업 스레드 | 대기 중인 요청 최대 32개, 큐에 있거나 실행 중인 요청 데이터 합계 최대 4MiB입니다. |

JSON으로 표현할 수 있는 값은 `new TextEncoder().encode(JSON.stringify(value)).byteLength`로 크기를 가늠할 수 있습니다. `undefined`, `NaN`, `Infinity`, 함수, 심벌, bigint, 순환 참조가 있는 객체 등을 저장하면 요청이 거부됩니다. 직렬화한 값이 너무 크면 SDK가 `RangeError`를 반환합니다. 키 규칙 위반, 큐 용량 초과, 디스크 오류는 `NativeError`로 전달될 수 있습니다.

## 저장 위치

호스트는 패키지 매니페스트의 앱 ID, `WEBER_APP_ID`, `dev.weber.demo` 순으로 사용할 ID를 정합니다. 운영체제의 각 기본 디렉터리에 `weber/apps/<ID의 SHA-256>/<영역>`을 붙입니다. ID를 바꾸면 다른 저장소를 사용합니다. 개발 빌드에서 데이터가 사라진 것처럼 보이면 `getAppPaths()`를 먼저 확인하세요.

`store.json`은 `config`와 `data`에만 있습니다. `cache`는 경로만 조회할 수 있습니다. Servo의 브라우저 저장소는 별도의 `browser-profile` 디렉터리를 사용합니다. 사용자가 저장할 위치를 선택해야 한다면 [텍스트 파일](files.md) API를 사용하세요.

## 실행 순서와 오류 복구

작업 스레드는 요청을 순서대로 처리합니다. 쓰기 작업은 임시 파일을 동기화한 뒤 해당 영역의 저장소 파일을 원자적으로 교체합니다. 읽고 나서 쓰는 과정은 별개의 두 작업입니다. 두 창이 같은 객체를 수정하면 서로의 변경을 덮어쓸 수 있으므로 한 곳에서만 쓰거나 초안마다 다른 키를 사용하세요.

SDK는 30초가 지나면 기다리기를 중단합니다. 이미 제출한 쓰기가 완료될 수 있으므로 재시도하기 전에 키를 다시 읽으세요. 이 API에는 `AbortSignal` 옵션이 없습니다. 저장소 파일이 손상됐거나 너무 크면 쓰기 요청도 실패합니다. 복구 작업에 앞서 해당 파일의 사본을 보관하세요.

관련 코드는 `sdk/storage.ts`와 `src/storage.rs`에서 확인할 수 있습니다.
