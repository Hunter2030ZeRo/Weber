# API 한눈에 보기

무엇을 만들지 정했다면 아래 표에서 필요한 모듈을 찾으세요. 각 문서에서 호출 형식, 반환값, 실패 조건과 예제를 함께 볼 수 있습니다.

## 화면에서 쓰는 API

| 하고 싶은 일 | 가져올 경로 | 대표 API |
| --- | --- | --- |
| 앱 등록, 화면 해제 | [@weber/runtime](runtime.md) | `defineApp`, `ApplicationOptions` |
| Solid 컴포넌트 표시 | [@weber/solid](runtime.md) | `defineSolidApp` |
| 창 생성, 크기와 상태 관찰, 닫기 보류 | [@weber/sdk/window](window.md) | `openWindow`, `onWindowsChanged`, `onCloseRequested` |
| 앱별 환경 설정과 데이터 보관 | [@weber/sdk/storage](storage.md) | `getValue`, `setValue`, `listKeys` |
| 시스템 클립보드에 텍스트 복사 | [@weber/sdk/clipboard](clipboard.md) | `readText`, `writeText` |
| 사용자가 선택한 UTF-8 파일 열기와 저장 | [@weber/sdk/files](files.md) | `openTextFile`, `saveTextFile` |
| 모니터 조회, 알림, 외부 링크 | [@weber/sdk/system](system.md) | `getSystemInfo`, `showNotification`, `openExternal` |
| 백엔드 메서드 호출, 구독, 바이너리 수신 | [@weber/sdk/backend](backend.md) | `invoke`, `subscribe`, `invokeBlob` |

예를 들어 현재 창의 제목과 앱 설정을 읽는 코드는 일반 Weber 창의 `mount`에서 호출할 수 있습니다.

```ts
import { currentWindow } from "@weber/sdk/window";
import { getValue } from "@weber/sdk/storage";

async function inspect() {
  const { id, title } = currentWindow();
  const theme = await getValue("theme");
  return { id, title, theme: theme ?? "system" };
}

void inspect().then(console.log).catch(console.error);
```

`currentWindow`는 즉시 스냅샷을 반환합니다. 디스크에서 읽는 `getValue`에는 `await`가 필요합니다. `inspect`를 `async`로 선언하면 어느 단계의 오류든 마지막 `catch`에서 처리할 수 있습니다.

## 도구와 백엔드에서 쓰는 API

| 실행 위치 | 모듈 | 용도 |
| --- | --- | --- |
| 프로젝트 생성 도구 | [@weber/sdk/init](cli.md) | `initFromArgs`, `initArguments`로 템플릿 생성 |
| Vite 설정 | [@weber/sdk/vite](frameworks.md) | `weber()`로 모듈 별칭과 변환 등록 |
| 개발용 HTML | [@weber/sdk/dev](frameworks.md) | 진입점 로드 후 `mount()` 호출 |
| Linux 백엔드 | [@weber/sdk/hyprland](hyprland.md) | `createHyprlandClient`로 작업 공간 변경 구독 |

## 패키지 이름과 별칭

이 문서는 `weber init`으로 만든 프로젝트를 기준으로 합니다. `sdk/package.json`에 기록된 이름은 `@hunter2030zero/weber-sdk`입니다. 생성기는 로컬 SDK 경로나 npm 별칭을 `@weber/sdk`라는 개발 의존성으로 등록합니다.

`@weber/runtime`과 `@weber/solid`는 생성된 프로젝트에서 사용하는 짧은 이름입니다. 각각 SDK의 `./runtime`과 `./solid`에 대응합니다. 생성된 `vite.config.mjs`와 `tsconfig.json`을 함께 유지하세요. 소스에서 패키지 루트 대신 표에 나온 하위 모듈을 가져오세요.

## 결과를 해석하는 법

- **즉시 반환** — 창 상태처럼 현재 알려진 값을 읽습니다. 창 크기 변경 요청은 실제 크기가 바뀌기 전에 끝날 수 있습니다.
- **Promise** — 완료 시점은 API마다 다릅니다. 예를 들어 새 창의 생성은 그 창의 첫 화면이 그려졌다는 뜻까지 담지 않습니다.
- **해제 함수** — 구독을 시작한 곳에서 반환값을 보관하고, 화면이 사라질 때 호출하세요.
- **취소** — 파일 선택을 취소하면 `null`을 받습니다. 코드에서 `AbortSignal`로 취소한 경우는 예외 처리 경로를 확인하세요.

함수명이 기억나면 **Ctrl K** 또는 **⌘ K**로 검색하세요. 웹 페이지의 일반 DOM API와 Weber 전용 API가 어디에서 실행되는지는 [실행 구조](architecture.md)에 설명되어 있습니다.
