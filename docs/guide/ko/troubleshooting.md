# 문제 해결

가장 먼저 실패하는 단계를 찾으세요. 타입 검사에서 멈출 때, 창이 뜨지 않을 때, 창 안에서 예외가 발생할 때는 각각 확인할 곳이 다릅니다.

## 실패한 단계 찾기

[생성한 앱](first-app.md)의 디렉터리에서 다음 명령을 하나씩 실행합니다. 처음 실패하는 지점에서 멈추세요. 빌드를 시작하기 전에 개발 창을 닫아 주세요.

```bash
npm run check
npm run dev
npm run build
npm start
```

| 처음 실패한 단계 | 먼저 확인할 사항 |
| --- | --- |
| `check` | 첫 번째 컴파일러 오류, 설치된 의존성, 프레임워크별 설정을 확인하세요. [프런트엔드 프레임워크](frameworks.md)를 참고하세요. |
| `dev` | SDK가 선택한 호스트, 백엔드 컴파일, Vite 시작 로그를 확인하세요. 서버가 호스트를 실행할 준비를 마치면 터미널에 `Weber development (SpiderMonkey)`가 출력됩니다. |
| `build` | 프로젝트 진입점, Vite 출력 옵션, 백엔드 입력 파일, 출력 디렉터리를 확인하세요. 빌드 중에 타입 검사를 다시 실행합니다. |
| `start` | `npm start`는 기존 `dist/app.json`을 읽습니다. 소스를 수정했다면 다시 빌드한 뒤 개발 모드와 비교하세요. |

## 네이티브 창이 뜨지 않을 때

Linux에서는 Wayland 데스크톱 세션의 터미널에서 앱을 실행하세요. Weber를 시작하는 셸의 환경을 확인합니다. SSH 셸, 컨테이너, X11 전용 세션에서는 컴포지터에 접근하지 못할 수 있습니다.

```bash
printf 'Wayland=%s\nHost=%s\n' "$WAYLAND_DISPLAY" "$WEBER_HOST"
./node_modules/.bin/weber --help
if [ -n "$WEBER_HOST" ]; then "$WEBER_HOST" --build-info; fi
```

자동 탐색을 사용할 때는 `WEBER_HOST`가 비어 있어도 정상입니다. 직접 설정하면 이 경로가 우선하므로 실행 파일을 지정해야 합니다. `sdkWorkflowVersion`, `targetOs`, `targetArch`와 사용하려는 기능의 프로토콜을 [런타임 요구 사항](distribution.md)과 비교하세요. [소스에서 빌드](index.md)했다면 Weber 저장소 루트에서 `bash scripts/run.sh --build-info`로 디버그 실행 파일을 확인할 수 있습니다.

- **`Could not install`** — 오류에 표시된 플랫폼 패키지와 정확히 일치하는 SDK 버전이 사용하는 npm 레지스트리에 있는지 확인하세요. 준비된 로컬 호스트가 있다면 `WEBER_HOST`로 선택할 수 있습니다.
- **`Invalid Weber runtime cache`** — 캐시 항목이 검증을 통과하지 못했습니다. 원본을 보존하고 `WEBER_CACHE_DIR="$(mktemp -d)" npm run dev`로 새 캐시 경로를 사용해 보세요. 우선순위가 높은 로컬 호스트가 없으면 새 복사본을 내려받을 수 있습니다.
- **`Servo revision mismatch`** — 저장소 루트에서 `git -C vendor/servo rev-parse HEAD` 결과를 `scripts/bootstrap.sh`의 리비전과 비교하세요. 기존 엔진 변경 사항을 보존하고 해당 Weber 리비전을 별도 디렉터리에 받아 준비하세요.

## 빈 창이나 Application error가 보일 때

개발 모드와 빌드된 앱 모두 진입점 스크립트보다 먼저 `sdk/diagnostics.mjs`를 불러옵니다. 잡히지 않은 오류, 리소스 로드 실패, 처리되지 않은 Promise 거부가 **Application error** 패널에 표시됩니다. 다른 작업을 하기 전에 메시지와 호출 스택에서 앱 코드가 처음 나타나는 위치를 기록하세요. 패널은 최근 오류로 내용을 바꾸고 긴 메시지를 잘라냅니다.

**Dismiss**는 패널을 닫습니다. 실패한 작업은 앱에서 별도로 복구해야 합니다. **Close window**는 네이티브 창에 닫기를 요청하므로 [저장 전 닫기 처리기](editor.md)가 창을 계속 열어 둘 수 있습니다.

| 메시지 또는 증상 | 다음 조치 |
| --- | --- |
| `Weber application entry did not define an app` | 개발용 HTML에 `id="aot-dom-root"`가 있고 `mount()` 호출 전에 진입점을 가져오는지 확인하세요. 진입점은 [defineApp](runtime.md)을 동기적으로 등록해야 합니다. |
| `Unable to load …` | 로드에 실패한 URL을 기록하세요. 빌드 후에만 발생한다면 `dist/app.json`의 `assets` 키와 경로 및 대소문자를 비교하세요. |
| `Node.js runtime API … is not available in Weber UI code` | 직접 가져온 모듈과 그 의존성을 함께 확인하세요. 사용자가 선택한 텍스트 파일에는 [파일 선택기](files.md)를 사용하고 Node 의존 코드는 [Bun 백엔드](bun.md)로 옮기세요. |
| 새로고침 후 버튼이 두 번 동작함 | `mount(root)`가 반환하는 정리 함수에서 리스너, 타이머, 구독을 해제하세요. [다시 마운트하는 테스트](testing.md)도 확인하세요. |

## 네이티브 호출이 실패하거나 반응이 없을 때

- **`Native window API unavailable`** — `npm run dev`로 열린 네이티브 창에서 확인하세요. 일반 브라우저로 Vite URL에 접속하면 Weber 호스트 브리지가 없습니다.
- **포커스 오류** — [클립보드](clipboard.md), [파일 선택기](files.md), [외부 URL](system.md) 요청은 포커스를 가진 창에서 시작하세요. 사용자가 명령을 실행할 때 `currentWindow().focused`를 확인합니다. 새 창은 포커스를 받기 전에 준비 상태가 될 수 있습니다.
- **`This application has no backend connection`** — `weber.json`에 백엔드가 선언되어 있는지 확인하고 백엔드를 수정한 후 개발 세션을 다시 시작하세요. SDK는 Vite를 시작하기 전에 백엔드를 빌드합니다. [백엔드 호출](backend.md)과 [네이티브 실행 파일](native.md)을 참고하세요.
- **저장한 값이 사라짐** — 두 실행의 앱 ID, 저장 영역, `getAppPaths()` 결과를 비교하세요. ID가 바뀌면 다른 [저장소](storage.md)를 사용합니다.
- **`Application file hash mismatch`** — 전용 출력 디렉터리에 소스부터 다시 빌드한 후 패키지를 새로 만드세요. 같은 빌드에서 생성된 파일과 매니페스트를 함께 사용해야 합니다.

## 재현 가능한 오류 기록하기

앱 디렉터리에서 먼저 빌드합니다. 이전 실행 기록과 섞이지 않도록 매번 새 파일을 사용하세요. 문제를 재현한 다음 창을 닫고 마지막 이벤트를 확인하세요.

```bash
npm run build
log="$(mktemp)"
WEBER_TELEMETRY="$log" npm start
printf 'Log: %s\n' "$log"
tail -n 20 "$log"
```

호스트는 한 줄에 JSON 객체 하나씩 추가합니다. `data.stage`, 해당하는 경우 `data.windowId`, 그리고 `hostElapsedMs`를 따라가며 오류 시점 근처에 `application-error`가 있는지 살펴보세요. 호스트가 이벤트를 기록하지 못해도 패널은 표시될 수 있습니다. 실행한 명령, SDK와 호스트 버전, 운영체제, 컴포지터, 예상 결과와 실제 결과, 최소 재현 예제를 함께 기록하세요. 로그를 공유하기 전에는 개인정보가 포함되어 있지 않은지 확인하세요.

관련 코드는 `sdk/diagnostics.mjs`, `sdk/dev.mjs`, `sdk/runtime-install.mjs`, `src/main.rs`, `src/telemetry.rs`에서 확인할 수 있습니다.
