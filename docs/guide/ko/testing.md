# 테스트와 호환성

앱을 배포할 때 사용할 호스트로 앱의 동작을 확인하세요. Weber 자체도 수정했다면 변경한 구성 요소를 다루는 소스 테스트를 추가로 실행합니다.

## 생성한 앱 테스트하기

앱의 `weber.json`이 있는 디렉터리에서 시작합니다. 개발 창을 닫은 다음 빌드를 진행하세요.

```bash
npm run check
npm run dev
npm run build
npm start
```

`check`는 프로젝트 의존성에 맞춰 `svelte-check`, Angular의 `ngc`, `vue-tsc` 또는 `tsc`를 실행합니다. 통과하면 선택된 검사기가 프로젝트를 받아들였다는 뜻입니다. 리소스 로딩과 시작 과정의 차이를 찾으려면 Vite 개발 창과 빌드된 앱을 모두 조작해 보세요.

| 테스트 동작 | 기대 결과 |
| --- | --- |
| [첫 번째 앱](first-app.md)에서 두 번 클릭하고 **Saved**가 표시되면 마지막 창을 닫았다가 다시 엽니다. | 앱 ID와 사용자 계정이 같으면 저장한 숫자가 표시됩니다. |
| [편집기](editor.md)의 내용을 수정한 후 창을 닫고 파일 선택기에서 취소합니다. 다시 저장하고 닫습니다. | 취소하면 초안이 남습니다. 저장에 성공하면 창을 닫을 수 있습니다. |
| [두 번째 창](window.md)을 열고 그 창만 닫습니다. | 원래 창을 계속 사용할 수 있습니다. 창 생성과 포커스 이동은 별도로 확인합니다. |
| [패키지](distribution.md) 전체를 다른 디렉터리로 옮긴 뒤 실행합니다. | 개발 서버가 꺼진 상태에서도 패키지에 포함된 호스트가 리소스와 설정한 백엔드를 불러옵니다. |

## 다시 마운트할 때의 동작 자동 검사하기

실험용 DOM 템플릿의 `src/main.ts`에 아래 코드를 넣으세요. 마운트할 때마다 이벤트 리스너가 정확히 하나만 동작하는지 검사합니다. 정리 코드를 지우면 첫 번째 리스너가 남아 두 번째 검사에서 실패합니다.

```ts
import { defineApp } from '@weber/runtime';

let hits = 0;
defineApp({
  mount(root) {
    root.textContent = 'Listener test';
    const onPing = () => { hits += 1; };
    window.addEventListener('demo-ping', onPing);
    return () => window.removeEventListener('demo-ping', onPing);
  },
  test() {
    hits = 0;
    window.dispatchEvent(new Event('demo-ping'));
    if (hits !== 1) throw new Error('Expected one listener, got ' + hits);
    return { hits };
  }
});
```

프로젝트 디렉터리에서 **빌드된 앱**을 실행하세요. 호스트가 파일 끝에 이벤트를 추가하므로 새 로그를 사용합니다.

```bash
npm run build
log="$(mktemp)"
WEBER_APP_TEST=1 WEBER_TELEMETRY="$log" npm start
grep -E '"stage":"(application-test|failure|application-error)"' "$log"
```

1. 패키지의 시작 코드가 앱을 마운트하고 애니메이션 프레임 두 번을 기다립니다. 동기식 `test()`를 호출하고, 앱을 해제했다가 다시 마운트한 뒤 `test()`를 한 번 더 호출합니다.
2. 두 결과를 `JSON.stringify`로 변환해 비교합니다. 시각, 임의의 ID, Promise를 제외하고 일정한 값이 담긴 객체를 반환하세요. 검증에 실패하면 예외를 던져야 합니다. 두 번 모두 `{ passed: false }`를 반환해도 일치 검사 자체는 통과할 수 있습니다.
3. 정상 종료와 함께 로그에 `data.stage`가 `application-test`이고 `hits`가 `1`, `remount`가 `true`인 이벤트가 있어야 합니다. 실패하면 오류와 `failure` 기록을 살펴보세요. 창이 닫혔더라도 결과가 없다면 원인을 확인해야 합니다.

테스트가 끝나면 호스트가 자동으로 닫기를 요청합니다. 저장하지 않은 변경 사항이 있을 때의 동작은 별도로 확인하세요. 두 번째 마운트 직후 테스트 훅이 실행되므로 비동기 로딩 완료까지 검증할 수는 없습니다. [런타임 수명 주기](runtime.md)와 [오류 진단](troubleshooting.md)을 참고하세요.

## Weber 자체 변경 검사하기

아래 명령은 생성한 앱에서 나와 **Weber 저장소 루트**에서 실행하세요. 새 체크아웃에서는 먼저 버전이 고정된 의존성을 준비해야 합니다. `--prepare-only`는 소스를 내려받아 패치를 적용하고 데모 의존성을 설치해 데모까지 빌드합니다. Rust 호스트 컴파일은 생략합니다. 이 리비전에서 [초기 빌드](index.md)를 이미 완료했다면 생략해도 됩니다.

```bash
bash scripts/bootstrap.sh --prepare-only
python3 scripts/check-servo-patches.py
cargo fmt --check --package weber-servo
cargo test --locked -p weber-ipc
cargo test --locked -p weber-servo
cargo clippy --locked --no-deps -- -D warnings
```

- 패치 검사는 원본 파일에 정해진 순서대로 패치를 적용한 결과와 실제 빌드 트리를 비교합니다. 성공 후 `artifacts/preview-patches.json`에서 결과를 확인하세요.
- IPC 크레이트는 메시지 경계를 검사합니다. 호스트 테스트에는 저장소와 창의 동작 규칙 검사가 포함됩니다. 모듈 파서의 작업 배분 검사만 실행하려면 `cargo test --locked -p weber-servo --test module_parsing`을 사용하세요. 이 테스트는 가상의 모듈 목록과 CPU 개수로 계획 로직을 확인합니다.
- Linux [Hyprland 클라이언트](hyprland.md)는 `node scripts/hyprland-client-test.mjs`로 검사합니다. 임시 로컬 소켓을 만들어 재연결, 나뉘어 도착하는 이벤트, 취소, 시간 초과를 확인합니다. 소켓 생성 권한이 필요하며 실제 컴포지터는 조작하지 않습니다.

## 호환성 프로필 읽기

`compatibility/profile.json`은 Web Platform Tests 파일 17개와 필수 시나리오 15개로 구성된 `weber-ui-2025-01-v1`을 정의합니다. 해시를 확인하는 파일 21개에는 테스트 도구와 라이선스도 들어 있습니다. 다음 명령은 프로필 잠금값을 검증하고 없거나 해시가 다른 입력 파일을 고정된 WPT 리비전에서 내려받습니다. 이 단계에서는 테스트를 준비만 합니다.

```bash
node scripts/prepare-wpt.mjs
```

전체 프로필을 실행하려면 Static Hermes 빌드 도구를 준비한 Linux Wayland 세션에서 기본 `target/debug` 경로와 비어 있는 로컬 포트 5188, 5189를 사용하세요. 이 실험적 절차는 추가 엔진을 내려받아 빌드합니다. JIT 전용 호스트에서는 AOT 검사를 실행할 수 없습니다.

```bash
bash scripts/bootstrap.sh --aot
node scripts/profile-smoke.mjs
```

최종 종료 상태와 `artifacts/compatibility-profile.json`의 `passed`를 확인하세요. 실행 중간 결과도 같은 경로에 기록됩니다. `cases`에서 Servo와 네이티브 AOT 양쪽의 결과를, `scenarios`에서 필수 앱 동작을, `checks`에서 빌드·타입·린트·포맷 결과를 확인합니다. `NOT_RUN`은 실행하지 않은 검사입니다. 빌드 지문이 현재 소스와 다르면 다시 빌드한 후 결과를 기록하세요.

프로필 통과는 선택된 테스트 범위에만 적용됩니다. 실제 장치 입력, 접근성, 다른 운영체제, 성능 측정은 각각 커밋과 호스트 빌드 정보, 플랫폼, 입력 방식과 결과를 따로 기록하세요. 프로그램으로 발생시킨 이벤트만으로는 실제 키보드와 입력기의 모든 상호작용을 재현할 수 없습니다.

관련 자료는 `src/application_bootstrap.js`, `sdk/runtime.ts`, `tests/module_parsing.rs`, `scripts/profile-smoke.mjs`, `docs/compatibility-target.md`에 있습니다.
