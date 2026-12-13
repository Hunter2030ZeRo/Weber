# 빠른 시작

Weber로 HTML, CSS, TypeScript를 사용하는 데스크톱 앱을 만들어 봅니다.

> **개발자 알파**
>
> 이 가이드는 Linux x64와 Wayland 환경을 기준으로 합니다.

## 개발 환경 준비

Weber는 Rust 호스트가 창을 열고 Servo가 화면을 그립니다. 두 구성 요소를 함께 빌드합니다.

- **빌드 도구** — Rust 2024 지원 툴체인과 Cargo, C/C++, CMake, Ninja, Git, Python 3, `pkg-config`
- **시스템 라이브러리** — Wayland, EGL, OpenGL, fontconfig, FreeType 등 Servo 개발 패키지
- **웹 도구** — Vite 7과 호환되는 Node.js, npm, pnpm

## Weber 빌드하기

빈 작업 폴더에서 실행하세요. `git switch`로 문서와 같은 버전을 선택합니다.

```bash
git clone https://github.com/Hunter2030ZeRo/Weber.git
cd Weber
git switch --detach 86e3545
bash scripts/bootstrap.sh
bash scripts/run.sh
```

첫 빌드는 브라우저 엔진을 컴파일하므로 시간이 걸립니다. 입력과 화면 갱신을 시험하는 데모 창이 열리면 성공입니다. 창을 닫으면 터미널로 돌아옵니다. 이후 같은 빌드를 열 때는 `bash scripts/run.sh`만 실행하세요.

`bootstrap.sh`는 지정된 Servo 0.8.0 소스에 Weber 패치를 적용하고 `app/`의 의존성과 UI를 준비한 뒤 `target/debug/weber-servo`를 만듭니다. 기본 경로는 SpiderMonkey JIT입니다. 첫 앱에는 Bun이나 Static Hermes가 필요하지 않습니다.

## 다음 단계

- **직접 만들기** — [첫 번째 앱](first-app.md)에서 클릭 수를 기억하는 앱을 만듭니다. 방금 연 `Weber` 폴더에서 시작하세요.
- **기능 찾기** — [API 한눈에 보기](api.md)에서 작업에 맞는 모듈을 고르세요.
- **구조 이해하기** — [실행 구조](architecture.md)에서 화면, 호스트, 백엔드 사이로 요청이 이동하는 과정을 따라가세요.
- **실행이 멈췄다면** — [문제 해결](troubleshooting.md)에서 터미널 메시지를 찾아보세요.

문서 기준은 [Weber 86e3545](https://github.com/Hunter2030ZeRo/Weber/tree/86e35455de2767f9068004d28dd0aca103e5e0a8), SDK `0.6.0-alpha.5`입니다. Windows x64와 macOS 구현은 실험 단계입니다. 사전 빌드된 패키지를 사용하는 조건은 [배포 가이드](distribution.md)를 참고하세요.
