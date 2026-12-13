# Weber Docs

[한국어 웹사이트](https://hunter2030zero.github.io/Weber/ko/) · [English website](https://hunter2030zero.github.io/Weber/en/)

[한국어 원문](ko/index.md) · [English Markdown](en/index.md)

Weber SDK `0.6.0-alpha.5` · [86e3545](https://github.com/Hunter2030ZeRo/Weber/tree/86e35455de2767f9068004d28dd0aca103e5e0a8)

처음 앱을 만든다면 빠른 시작과 첫 번째 앱을 순서대로 읽으세요. 이미 프로젝트가 있다면 API나 개발 명세에서 필요한 주제로 바로 이동할 수 있습니다.

New to Weber? Start with the quick start and build the counter. For an existing project, jump straight to a reference or specification.

## 문서 목록 · Contents

| | 한국어 | English |
| --- | --- | --- |
| 01 | [빠른 시작](ko/index.md) | [Quick start](en/index.md) |
| 02 | [첫 번째 앱](ko/first-app.md) | [Your first app](en/first-app.md) |
| 03 | [프로젝트 구조](ko/project.md) | [Project structure](en/project.md) |
| 04 | [문제 해결](ko/troubleshooting.md) | [Troubleshooting](en/troubleshooting.md) |
| 05 | [저장과 창 닫기](ko/editor.md) | [Saving before close](en/editor.md) |
| 06 | [프레임워크와 Vite](ko/frameworks.md) | [Frameworks and Vite](en/frameworks.md) |
| 07 | [Bun 백엔드](ko/bun.md) | [Bun backend](en/bun.md) |
| 08 | [네이티브 백엔드](ko/native.md) | [Native backend](en/native.md) |
| 09 | [패키징과 배포](ko/distribution.md) | [Packaging and distribution](en/distribution.md) |
| 10 | [API 한눈에 보기](ko/api.md) | [API overview](en/api.md) |
| 11 | [앱 시작과 수명 주기](ko/runtime.md) | [App lifecycle](en/runtime.md) |
| 12 | [창 관리](ko/window.md) | [Windows](en/window.md) |
| 13 | [앱 저장소](ko/storage.md) | [Storage](en/storage.md) |
| 14 | [클립보드](ko/clipboard.md) | [Clipboard](en/clipboard.md) |
| 15 | [텍스트 파일](ko/files.md) | [Text files](en/files.md) |
| 16 | [시스템과 알림](ko/system.md) | [System and notifications](en/system.md) |
| 17 | [백엔드 호출](ko/backend.md) | [Backend calls](en/backend.md) |
| 18 | [Hyprland와 패널](ko/hyprland.md) | [Hyprland and panels](en/hyprland.md) |
| 19 | [실행 구조](ko/architecture.md) | [Runtime architecture](en/architecture.md) |
| 20 | [CLI 명령어](ko/cli.md) | [CLI commands](en/cli.md) |
| 21 | [설정과 매니페스트](ko/config.md) | [Configuration and manifests](en/config.md) |
| 22 | [IPC 프로토콜](ko/ipc.md) | [IPC protocol](en/ipc.md) |
| 23 | [테스트와 호환성](ko/testing.md) | [Testing and compatibility](en/testing.md) |

## 웹사이트 빌드 · Build the site

저장소 루트에서 Python 3.10 이상을 사용하세요. 문서 빌드에는 Rust 호스트와 Servo 빌드가 필요하지 않습니다.

Run from the repository root with Python 3.10 or newer. Building the docs is independent of compiling the Rust host and Servo.

```bash
python3 -m venv target/docs-venv
target/docs-venv/bin/python -m pip install -r docs/guide/requirements.txt
target/docs-venv/bin/python docs/guide/build.py
```

`docs/guide/dist/index.html`을 열면 한국어로 시작합니다. 영어 첫 화면은 `dist/en/index.html`입니다. 오프라인으로 공유할 때는 `dist/`의 내용을 통째로 복사하세요. `Ctrl K` 또는 `⌘ K`로 현재 언어의 본문과 예제를 검색합니다. 화살표로 결과를 고르고 Enter로 이동합니다. 소스 링크는 인터넷 연결이 필요합니다.

Open `docs/guide/dist/index.html` to start in Korean or `dist/en/index.html` for English. Copy the complete `dist/` tree to share offline. Use `Ctrl K` or `⌘ K` to search text and examples in the active language. Select a result with the arrow keys and press Enter. Only external links such as source references need internet access.

## GitHub Pages

`main`에 `docs/guide/` 또는 [배포 워크플로](../../.github/workflows/docs.yml) 변경을 푸시하면 두 언어의 문서를 검사하고 `dist/`만 배포합니다. 수동 배포는 GitHub Actions의 **Publish Weber Docs**에서 `main`을 선택하세요.

Pushing changes to `docs/guide/` or the [workflow](../../.github/workflows/docs.yml) on `main` validates both languages and publishes only `dist/`. To redeploy manually, run **Publish Weber Docs** on `main` in GitHub Actions.

## 문서 변경 · Editing

- 두 언어에서 파일명과 절의 순서를 맞추고 코드 블록은 동일하게 유지하세요. 새 페이지는 `build.py`의 `GROUPS`와 위 목록에 등록합니다. 같은 언어의 문서는 `[창 관리](window.md)`처럼 연결하세요.
- `build.py`는 두 언어의 제목 단계, 코드 예제, 표 구조, 로컬 링크, 소스 경로와 SDK 공개 이름을 확인합니다. 타입과 실제 동작은 별도 테스트가 필요합니다. 새 버전으로 갱신할 때 `REV`와 빠른 시작의 커밋도 확인하세요.
- Keep matching filenames, heading order and identical fenced examples in both languages. Add new pages to `GROUPS` in `build.py` and to the table above. Use sibling links such as `[Windows](window.md)`.
- The build checks paired heading levels, fenced examples, table structure, local links, source paths and named SDK exports. Test signatures and behavior separately. When updating the release, review `REV` and the commit pinned in both quick starts.

[Weber repository](../../README.md) · [SDK manifest](../../sdk/package.json)
