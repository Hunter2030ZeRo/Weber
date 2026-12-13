# 실행 구조

[첫 번째 앱](first-app.md)에서 버튼을 누르면 어느 코드가 숫자를 저장하고, 누가 화면을 다시 그릴까요? 창이 열리고 닫히는 과정을 따라가며 화면, Rust 호스트, 선택적 백엔드가 맡는 일을 알아봅니다.

## 코드가 실행되는 곳

| 구성 요소 | 역할 | 수명과 공유 범위 |
| --- | --- | --- |
| CLI와 Vite | 개발 서버, 타입 검사, 번들 생성 | 개발하거나 빌드할 때 사용합니다. 패키지는 Vite 서버 없이 실행됩니다. |
| Rust 호스트 | 이벤트 루프, 창, OS 기능과 백엔드 연결 | 실행한 앱 인스턴스의 여러 창을 관리합니다. |
| Servo와 WebView | 웹 문서, JavaScript, 레이아웃과 그리기 | 일반 창들은 한 Servo 인스턴스를 공유합니다. 창마다 WebView와 문서, 렌더링 컨텍스트가 있습니다. |
| 저장소 작업 스레드 | 앱 전용 JSON 읽기와 쓰기 | 첫 요청 때 생성되며 같은 호스트의 창들이 작업 큐를 공유합니다. |
| 앱 백엔드 | 앱이 정의한 메서드와 이벤트 제공 | 설정한 경우 호스트가 자식 프로세스 하나를 시작해 같은 인스턴스의 창들이 공유합니다. |

새 창에서 기존 창의 전역 변수나 컴포넌트 상태에 접근할 수 있다고 가정하지 마세요. 창마다 선택한 탭은 UI에, 다시 실행해도 유지할 설정은 [저장소](storage.md)에, 여러 창이 함께 변경하는 작업 큐는 [백엔드](backend.md)에 두는 식으로 나눌 수 있습니다.

## 창이 열리기까지

1. **진입점 선택.** `weber dev`는 로컬 Vite URL을 호스트에 넘깁니다. `weber run dist`는 `--app`으로 빌드 폴더를 넘깁니다. 패키지의 앱 전용 실행 파일은 인수 없이 시작할 때 `manifest.json`에서 자기 이름을 확인해 앱 폴더를 찾습니다.
2. **앱 준비.** 빌드된 앱은 [매니페스트와 파일](config.md)을 검사한 뒤 앱 ID에서 파생한 전용 호스트 이름으로 `weber-app://<host>/web.html`을 엽니다. 호스트가 생성한 HTML은 등록된 CSS와 `web.js`, 진단 코드, 시작 코드를 로드합니다. 백엔드가 있으면 호스트가 창을 만들기 전에 프로세스를 시작합니다.
3. **창 생성.** 일반 창 경로에서 `App::resumed`가 Servo와 `weber-app` 프로토콜을 초기화합니다. `Running::create`가 winit 창, 렌더링 컨텍스트, 브리지와 WebView를 연결합니다. 첫 창의 ID는 `1`입니다.
4. **UI 시작.** 진입 모듈이 [`defineApp`](runtime.md)으로 등록한 앱을 `#aot-dom-root`에 마운트합니다. 개발 환경에서는 [`@weber/sdk/dev`](frameworks.md)가, 빌드된 웹 앱에서는 `src/application_bootstrap.js`가 이 호출을 담당합니다.

[`openWindow()`](window.md)는 같은 앱의 URL로 새 창을 엽니다. 반환된 Promise가 이행되면 네이티브 창이 생성된 상태입니다. 첫 프레임 표시나 키보드 포커스 획득을 뜻하지는 않습니다.

## 버튼 클릭부터 저장까지

첫 번째 앱의 `await setValue("clicks", count + 1)` 호출을 따라가 보세요. 이 경로는 Bun이나 별도의 앱 백엔드 없이 작동합니다.

```text
UI  →  sdk/storage.ts  →  sdk/window.ts
                              ↓
                    Delegate::host_exchange
                              ↓
                    native::exchange_value
                              ↓
                    storage::submit  →  WeberStorage
                                             ↓
UI  ←  Promise  ←  storage.poll  ←  queued reply
```

1. winit이 포인터 입력을 전달하면 `src/input.rs`가 해당 WebView에 이벤트를 보냅니다. 문서의 클릭 핸들러가 버튼을 잠시 비활성화하고 `setValue`를 호출합니다.
2. `sdk/storage.ts`는 JSON 값과 크기를 검사한 뒤 `storage.start` 요청을 만듭니다. `sdk/window.ts`의 공용 전송 함수가 호스트에 전달합니다.
3. 호스트가 호출 문서와 요청을 확인하고 `storage::submit`으로 작업을 등록합니다. 이때 돌려주는 요청 ID는 접수 번호입니다. 파일 쓰기는 `WeberStorage` 작업 스레드가 순서대로 처리합니다.
4. 대기 중인 요청이 있으면 SDK는 약 8 ms 후 `storage.poll`로 결과를 확인하고 필요할 때만 다음 확인을 예약합니다. 성공하면 Promise가 이행되고 예제의 클릭 수가 올라갑니다. 오류가 발생하면 예제는 기존 숫자를 유지하고 오류를 표시합니다.

같은 전송 경로를 사용하는 API라도 완료 시점은 다릅니다. `currentWindow()`는 호스트에 있는 스냅샷을 즉시 읽습니다. 창을 조작하는 명령은 이벤트 루프가 큐에서 꺼내 처리합니다. 창 상태 구독은 중간 상태를 합칠 수 있으므로 마지막 값을 기준으로 UI를 그리세요.

[백엔드 호출](backend.md)은 다른 경로입니다. 호스트가 요청을 자식 프로세스에 전달하고 응답을 요청 ID와 연결합니다. 구독 이벤트는 호스트를 깨우고 요청한 창의 문서로 전달됩니다. 프로세스 간 메시지 형식은 [IPC 명세](ipc.md)에 있습니다.

## 문서 교체와 종료

브리지는 창의 웹 문서와 호스트 사이에서 요청을 전달합니다. 일반 창의 SDK 호출은 실행을 시작한 출처의 최상위 문서에 연결됩니다. 출처는 URL의 스킴, 호스트, 포트로 구분합니다. 일반 브라우저에서 개발 URL만 열면 Weber의 네이티브 API는 사용할 수 없습니다.

같은 문서 안에서 브라우저 방문 기록만 바꾸면 연결이 유지됩니다. 새 문서로 넘어가면 호스트가 이전 문서의 백엔드, 저장소, 클립보드, 파일, 시스템 요청과 창 구독을 정리합니다. 새 문서에서 구독을 다시 등록하세요. 이미 접수된 파일 쓰기는 끝날 수 있으므로 새로고침 뒤에는 저장한 값을 다시 읽으세요.

창 닫기 요청은 [`onCloseRequested`](window.md)로 처리할 수 있습니다. 저장 결과를 기다려야 한다면 이 콜백에서 저장을 마친 뒤 `true`를 반환하세요. 마지막 일반 창을 닫으면 호스트가 이벤트 루프를 종료하고 공유 리소스를 해제합니다.

## 프레임이 표시되는 시점

Servo가 새 프레임을 준비하면 `notify_new_frame_ready`가 창에 다시 그리기를 요청합니다. `RedrawRequested`가 도착하면 호스트는 해당 창의 렌더링 컨텍스트를 활성화하고 `WebView::paint`, `pre_present_notify`, `present` 순으로 호출합니다. DOM 변경, 저장 완료, 프레임 표시는 서로 다른 시점입니다.

일반 창의 winit 루프는 대기 중인 활성화 요청의 기한이 없으면 `Wait` 상태로 들어갑니다. Servo나 네이티브 명령이 루프를 깨울 수 있습니다. UI 애니메이션은 [프레임워크](frameworks.md)의 렌더링 주기나 `requestAnimationFrame`에 맞추세요.

## 실행 모드와 플랫폼 경계

| 경로 | 적용 범위 |
| --- | --- |
| SpiderMonkey JIT | 기본 개발 및 빌드 경로입니다. Servo가 웹 번들을 실행합니다. |
| Static Hermes AOT | Linux의 실험적 앱 코드 실행 경로입니다. 호환되는 `app.so`와 호스트가 필요합니다. Servo가 계속 문서와 렌더링을 담당하며 어댑터가 DOM 작업을 전달합니다. |
| Wayland 패널 | Linux `layer-shell` 호스트와 JIT 전용 앱, 호환 컴포지터가 필요합니다. 패널은 앱 백엔드를 사용할 수 있지만 키보드 포커스를 요청하지 않습니다. 네이티브 창 API나 텍스트 입력에는 일반 창을 사용하세요. |

`--backend native`는 별도의 실행 파일을 연결합니다. UI의 AOT 여부와 독립적이므로 JIT 앱에서도 [네이티브 백엔드](native.md)를 사용할 수 있습니다. 패널과 일반 창의 예는 [Hyprland](hyprland.md)에서 확인하세요.

## 구현 위치

| 변경하려는 동작 | 먼저 읽을 코드 |
| --- | --- |
| 앱 선택과 에셋 로드 | `src/main.rs`, `src/assets.rs`, `src/application_bootstrap.js` |
| 창 생성, 입력, 그리기 | `src/host.rs`의 `App`, `Running`, `Delegate`와 `src/input.rs` |
| 문서 교체와 네이티브 명령 | `src/bridge.rs`, `src/native.rs`, `sdk/window.ts` |
| 저장소와 OS 연동 | `src/storage.rs`, `src/platform/mod.rs`와 각 운영체제의 하위 디렉터리 |
| 백엔드와 IPC | `sdk/backend.ts`, `src/backend.rs`, `crates/weber-ipc/` |
| AOT와 패널 | `src/aot.rs`, `src/dom.rs`, `src/dom_adapter.js`, `src/platform/linux/layer.rs` |
