# 프로젝트 구조

개발할 때는 `weber.json`이 있는 폴더를, 빌드한 앱을 실행할 때는 `app.json`이 있는 폴더를 사용합니다.

## 직접 편집하는 파일

```text
hello-weber/
├── weber.json
├── package.json
├── tsconfig.json
├── vite.config.mjs
├── index.html
├── src/
│   ├── main.ts
│   └── style.css
└── backend/         (optional)
```

| 파일 | 바꿀 때 | 주의점 |
| --- | --- | --- |
| `weber.json` | 앱 ID, 이름, 버전, 진입점, 백엔드 지정 | [설정 명세](config.md)에 맞춰 작성합니다. |
| `src/main.ts` | 화면 구성과 이벤트 처리 | `dom` 템플릿 기준입니다. 프레임워크에 따라 확장자가 달라집니다. |
| `src/style.css` | 글꼴과 배치 변경 | 진입점에서 가져와야 번들에 들어갑니다. |
| `index.html` | 개발 모드의 기본 HTML 변경 | `aot-dom-root`와 진입점 import를 유지하세요. |
| `package.json` | 의존성과 npm 스크립트 변경 | SDK가 로컬 경로를 가리키면 저장소를 이동한 후 경로를 확인하세요. |
| `tsconfig.json`, `vite.config.mjs` | 타입 검사와 빌드 도구 설정 | 별칭을 두 파일에서 일치시키세요. [Vite 연동](frameworks.md)을 참고하세요. |
| `backend/` | 창끼리 공유하는 작업이나 OS 연동 | [Bun](bun.md) 또는 [네이티브 실행 파일](native.md)을 선택하세요. |

## 어디에 코드를 넣을까?

버튼 색을 바꾸는 코드는 `src/`에 둡니다. 파일 선택 대화 상자는 [files](files.md)로 열 수 있어 백엔드가 필요 없습니다. 여러 창에서 하나의 작업 큐를 쓰거나 기존 네이티브 프로그램에 계산을 맡기려면 별도 프로세스에 메서드를 정의하고 [backend](backend.md)로 호출하세요.

개발용 HTML에서만 스타일이나 앱 초기화를 추가하면 빌드 후에는 빠질 수 있습니다. 공통 초기화는 `weber.json`의 `entry`가 가리키는 모듈에 두세요. 진입점 이름을 바꾸면 `index.html`의 import도 고칩니다.

## 실행 단계별 결과물

| 명령 | 읽는 것 | 결과 |
| --- | --- | --- |
| `npm run dev` | 프로젝트, 개발용 HTML | Vite 서버와 호스트 창 |
| `npm run check` | 프로젝트 타입 설정 | 오류 위치 또는 성공 종료 |
| `npm run build` | 진입점, 설정, 의존성 | `dist/app.json`, `web.js`, 선택적 CSS·백엔드, 빌드 기록 `build.json` |
| `npm start` | `dist/` | 마지막으로 빌드한 앱 |
| `npm run package` | 프로젝트와 호환 런타임 | 다시 빌드한 뒤 배포용 폴더 생성 |

`dist/`에서 직접 수정한 파일은 해시 검사에 실패하거나 다음 빌드에서 사라질 수 있습니다. 원본을 고치고 다시 빌드하세요. 자세한 인수와 출력 경로는 [CLI](cli.md)에 있습니다.
