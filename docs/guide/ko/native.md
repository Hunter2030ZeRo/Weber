# 네이티브 백엔드

컴파일한 프로그램을 UI와 함께 실행합니다. 기본 Rust 카운터 예제는 여러 화면이 상태 하나를 공유하고, 메서드로 그 값을 바꾸고, 구독으로 변경 내용을 받는 방법을 보여 줍니다. 다른 언어도 같은 [IPC 프로토콜](ipc.md)을 사용할 수 있습니다.

## Rust 카운터 실행하기

Weber 빌드 준비를 마친 저장소 루트에서 Cargo 패키지와 잠금 파일을 포함하는 프로젝트를 만듭니다. 에디션 2024를 지원하는 Rust 도구 모음을 사용하세요.

```bash
node sdk/cli.mjs init ../native-counter native
cd ../native-counter
npm install
npm run dev
```

첫 `counter.watch` 이벤트가 화면에 `0`을 표시하고 **Increment** 버튼을 활성화합니다. 한 번 누르면 `1`이 됩니다. 값은 백엔드 메모리에 있으므로 재시작하면 초기화됩니다. 다른 UI로 시작하려면 저장소 루트에서 `node sdk/cli.mjs init ../my-app react --backend native`처럼 실행하세요. 백엔드는 복사되며 UI는 직접 연결해야 합니다.

| 파일 | 역할 |
| --- | --- |
| `weber.json` | 백엔드와 빌드할 바이너리 지정 |
| `backend/Cargo.toml`, `backend/Cargo.lock` | 빌드 의존성 정의와 버전 고정 |
| `backend/src/main.rs` | 입력 처리, 카운터 상태, 구독자 목록, 응답 전송 |
| `src/main.ts` | 구독 등록, 증가 요청, 구독 정리 |

## 실행 파일 지정하기

`weber.json`의 `backend` 속성에 다음 두 형식 중 하나를 사용하세요. 각 코드 블록은 해당 속성의 값입니다.

### Cargo로 빌드하기

```json
{
  "runtime": "native",
  "cargoManifest": "backend/Cargo.toml",
  "bin": "weber-native-backend"
}
```

`bin`은 Cargo 바이너리 타깃 이름입니다. 영문자, 숫자, 밑줄, 하이픈으로 이루어진 1~128자로 지정하고 첫 글자에는 하이픈을 쓰지 마세요. SDK가 지정한 타깃으로 `cargo build --locked`를 실행해 Cargo의 빌드 결과 메시지에서 실행 파일 경로를 읽습니다. 실행 파일을 정확히 하나로 특정할 수 있어야 합니다. 개발 중에는 디버그 프로필을 쓰며 일반 앱 빌드에는 `--release`가 추가됩니다.

의존성을 변경하면 잠금 파일도 갱신하세요. `WEBER_CARGO`로 Cargo 실행 경로를 선택할 수 있습니다. Rust 코드를 바꾼 뒤에는 `npm run dev`를 다시 시작하세요.

### 미리 빌드한 프로그램 사용하기

```json
{
  "runtime": "native",
  "executable": "build/my-backend"
}
```

이 형식에서는 `cargoManifest`와 `bin`을 빼세요. 두 형식 모두 정의되지 않은 속성을 추가하면 SDK가 거부합니다. 지정한 Cargo 설정 파일과 미리 빌드한 파일은 실제 경로를 따라갔을 때 모두 프로젝트 안의 일반 파일이어야 합니다. 네이티브 실행 파일은 비어 있지 않고 256MiB 이하여야 하며 대상 시스템과 호환돼야 합니다. 별도 런타임 라이브러리가 필요하면 배포 계획에 포함하세요.

## 카운터와 화면 연결하기

예제에서는 값을 표시하는 경로와 바꾸는 경로를 분리합니다. 버튼은 변경 요청만 보내고 화면은 구독 이벤트가 도착할 때 갱신합니다. 이렇게 하면 한 번 클릭했는데 화면의 숫자가 두 번 올라가는 실수를 피할 수 있습니다.

```ts
import { invoke, subscribe } from '@weber/sdk/backend';

function connectCounter(button: HTMLButtonElement, output: HTMLElement) {
  const report = (error: Error) => { output.textContent = error.message; };
  const stop = subscribe<number>('counter.watch', null, count => {
    output.textContent = String(count);
  }, { onError: report });
  button.onclick = () => { void invoke<number>('counter.increment').catch(report); };
  return () => {
    button.onclick = null;
    stop();
  };
}
```

이 도우미를 사용하면 `mount`에서 `connectCounter(button, output)`의 결과를 반환하세요. 아래 메서드는 이 예제의 Rust 백엔드에 정의된 앱 전용 메서드입니다.

| 메서드 | 입력 | 결과 |
| --- | --- | --- |
| `counter.read` | `null` | 현재 32비트 부호 없는 정수 값 |
| `counter.increment` | `null` | 최댓값에 도달할 때까지 1을 더하고 구독자에게 통지한 뒤 현재 값 반환 |
| `counter.watch` | `null` | 초기값을 즉시 보내고 변경값을 계속 보내는 구독 |
| `echo` | JSON | 입력한 값 그대로 |
| `info` | `null` | `runtime`과 `pid`가 담긴 객체 |

## 창 없이 테스트하기

먼저 개발 앱을 닫으세요. Linux에서 생성한 프로젝트 디렉터리로 이동해 자식 프로세스에 요청 두 개를 보냅니다. 이 예제는 Cargo의 기본 출력 디렉터리를 사용하며, 표준 입력이 닫히면 종료됩니다.

```bash
cargo build --locked --manifest-path backend/Cargo.toml --bin weber-native-backend
backend/target/debug/weber-native-backend <<'EOF'
{"op":"subscribe","id":1,"method":"counter.watch","params":null}
{"op":"call","id":2,"method":"counter.increment","params":null}
EOF
```

아래 네 줄이 출력됩니다. JSON 키 순서는 달라질 수 있습니다. 구독 이벤트에는 ID 1이 유지되고, 호출 결과는 ID 2로 돌아옵니다.

```jsonl
{"protocol":1,"ready":true,"runtime":"rust"}
{"id":1,"kind":"event","value":0}
{"id":1,"kind":"event","value":1}
{"id":2,"ok":true,"result":1}
```

첫 준비 응답이 오지 않으면 프로그램이 입력을 기다리기 전에 시작 메시지를 쓰고 버퍼를 비우는지 확인하세요. 진단 로그는 표준 오류로 보내세요. 이 테스트는 자식 프로세스의 프로토콜만 확인합니다. UI와 호스트를 함께 확인하려면 `npm run build` 후 `npm start`를 실행하세요.

## 패키지 만들고 확인하기

`npm run package`를 실행하세요. SDK는 앱 리소스 옆에 프로그램을 `backend` 또는 `backend.exe`로 복사합니다. `app.json`에 `runtime: "native"`, `protocol: 1`과 SHA-256을 기록하고 호스트가 `nativeBackendProtocol: 1`을 지원하는지 확인합니다. 호스트는 실행 전에 경로, 파일 크기, 실행 파일 헤더, 해시를 확인합니다.

Linux는 ELF를 사용합니다. 실험 단계의 Windows와 macOS 구현은 각각 PE와 단일 아키텍처 64비트 Mach-O를 검사합니다. 실제 배포 대상에서 테스트하세요. 프로그램은 네이티브 권한으로 실행되며 실행 시 Cargo가 필요 없습니다. 해시가 일치하면 매니페스트와 파일이 일치한다는 뜻이며 배포자 신원까지 확인되는 것은 아닙니다.

구현은 `sdk/backend-build.mjs`, `sdk/build.mjs`, `src/assets.rs`, `examples/native/backend/src/main.rs`에서 확인하세요. [백엔드 API](backend.md)와 [IPC 명세](ipc.md)에서 이어서 볼 수 있습니다.
