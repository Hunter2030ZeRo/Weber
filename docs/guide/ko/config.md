# 프로젝트 설정과 앱 매니페스트

프로젝트의 `weber.json`을 편집하면 `weber build`가 실행에 필요한 `app.json`을 만듭니다. 소스와 빌드 결과물의 필드, 검증 시점, 크기 제한을 구분해 두면 실행 단계에서 생기는 문제를 쉽게 찾을 수 있습니다.

## weber.json 작성하기

다음은 `src/main.ts`를 진입점으로 쓰는 JIT 앱의 전체 설정입니다. 프로젝트 루트에 저장하세요.

```json
{
  "schemaVersion": 1,
  "id": "dev.example.hello-weber",
  "name": "Hello Weber",
  "version": "0.1.0",
  "entry": "src/main.ts"
}
```

| 필드 | 형식과 의미 |
| --- | --- |
| `schemaVersion` | 필수 숫자. 현재 형식은 `1`입니다. 문자열 `"1"`은 거부합니다. |
| `id` | 필수 문자열. ASCII 영문자, 숫자, `.`, `-`, `_` 중 1~200자입니다. macOS 번들에서는 `_`를 제외하세요. |
| `name` | 필수 표시 이름. 비어 있으면 안 됩니다. 호스트 한도는 UTF-8 1,024바이트입니다. 초기 문서 제목과 Linux 런처에 쓰입니다. |
| `version` | 필수 문자열. 호스트 한도는 UTF-8 100바이트입니다. 빌드 도구는 SemVer를 검사하지 않습니다. macOS 번들에는 비어 있지 않은 값을 쓰세요. |
| `entry` | 필수 문자열. 프로젝트 내부의 기존 모듈 경로입니다. 상대 경로의 기준은 프로젝트 루트입니다. 심볼릭 링크를 따라가도 프로젝트 안에 있어야 합니다. |
| `backend` | 선택 사항. 생략하면 백엔드 프로세스를 시작하지 않습니다. 사용하려면 아래 형식 중 하나를 고르세요. |

> **앱 ID는 데이터 경로를 결정합니다**
>
> 같은 `id`로 두 앱을 실행하면 같은 [저장소](storage.md)를 사용합니다. `dom`과 `notes` 템플릿은 모두 `dev.weber.notes`로 시작합니다. 앱을 복제한 직후 독립적인 ID를 지정하고, 출시 후 변경할 때는 데이터 이전을 계획하세요.

`dev`와 `build`는 메타데이터를 읽습니다. `check`는 타입 검사만 수행합니다. 진입점을 바꿀 때는 개발용 `index.html`에 생성된 `import`도 함께 바꾸세요. 빌드는 `entry`를 직접 읽고, 개발 서버는 HTML에서 모듈을 불러옵니다.

## 백엔드 설정

아래 JSON 조각 중 하나를 최상위 객체에 합치세요. 각 경로는 프로젝트 루트 기준입니다.

### Bun

```json
{ "backend": "backend/main.mjs" }
```

[Bun](bun.md)이 진입점과 실행 어댑터를 하나의 실행 파일로 컴파일합니다. `WEBER_BUN`으로 기본 명령 `bun`을 바꿀 수 있습니다.

### Cargo

```json
{
  "backend": {
    "runtime": "native",
    "cargoManifest": "backend/Cargo.toml",
    "bin": "weber-native-backend"
  }
}
```

[네이티브 백엔드](native.md)의 `bin`은 Cargo 바이너리 타깃 이름입니다. ASCII 영숫자 또는 `_`로 시작하고 이후에는 `-`도 허용하며 최대 128자입니다. `cargo build --locked`로 빌드하므로 `Cargo.lock`을 준비하세요. `dev`는 개발 프로필을, `build`는 릴리스 프로필을 사용합니다. `WEBER_CARGO`로 `cargo` 명령을 바꿀 수 있습니다.

### 미리 빌드한 실행 파일

```json
{ "backend": { "runtime": "native", "executable": "bin/helper" } }
```

`executable`과 `cargoManifest`·`bin` 조합은 상호 배타적입니다. 네이티브 설정에 다른 키가 있으면 거부합니다. 실행 파일은 비어 있지 않은 일반 파일로 최대 256 MiB이며 실행 플랫폼과 [IPC 규약](ipc.md)에 맞아야 합니다.

## 빌드 결과 읽기

기본 출력에서 다음 파일을 확인하세요. `app.json`의 모르는 필드는 호스트가 거부하므로 앱 자체의 설정은 별도 파일로 관리하세요.

| 파일 | 용도 |
| --- | --- |
| `dist/app.json` | 호스트가 읽는 실행 매니페스트입니다. `schemaVersion`, `id`, `name`, `version`과 `assets`를 포함합니다. |
| `dist/web.js` | 필수 웹 번들입니다. AOT 빌드에도 포함됩니다. |
| `dist/style.css` | CSS가 생성될 때의 기본 이름입니다. 호스트는 `text/css`로 시작하는 모든 등록 스타일을 로드합니다. |
| `dist/backend` | 백엔드를 설정했을 때만 생성합니다. Windows에서는 `backend.exe`입니다. |
| `dist/app.so` | AOT 빌드의 네이티브 유닛입니다. |
| `dist/build.json` | `sdkVersion`, `project`, `entry`, `entrySha256`, `engines`, `nativeOptimization`을 기록합니다. 로컬 경로가 들어갈 수 있고 기본 배포 패키지에서는 제외됩니다. |

`assets`의 키는 `/web.js`처럼 `/`로 시작하는 URL 경로입니다. 값은 파일의 상대 경로 `file`, 소문자 16진수 SHA-256인 `sha256`, 응답 형식 `mime`으로 구성됩니다. 예를 들어 아래 명령으로 실제 빌드의 웹 번들 항목을 확인할 수 있습니다.

```bash
node -p "require('./dist/app.json').assets['/web.js']"
```

`backend`는 빌드 후 `runtime`, `file`, `sha256`과 함께 Bun이면 `bunVersion`, 네이티브이면 `protocol: 1`을 기록합니다. AOT의 `nativeUnit`은 `file`, `sha256`을 포함하며 `engine`의 `hermesRevision`, `abi`와 항상 쌍으로 제공해야 합니다.

호스트는 선택 필드 `windowDecorations`(기본 `true`)와 `parallelModuleList`(Linux 모듈 목록의 에셋 경로)도 이해합니다. 현재 SDK 빌드는 이 필드를 `weber.json`에서 복사하지 않습니다. 창 테두리는 [창 API](window.md)로 제어하세요.

## 로드 시 제한과 오류

| 대상 | 호스트 제한 |
| --- | --- |
| `app.json` | 최대 1 MiB, 스키마 `1` |
| `assets` | 최대 1,024개, 합계 64 MiB 이하 |
| 개별 에셋, `app.so` | 파일당 최대 16 MiB |
| 에셋 경로와 MIME | 경로에 `?`와 `#` 금지. MIME은 유효한 HTTP 헤더 값이며 최대 200바이트 |
| 백엔드 | 최대 256 MiB. 에셋으로 중복 제공할 수 없음 |

`Application file hash mismatch`가 나오면 출력 파일이 바뀐 것입니다. 원본을 수정하고 `npm run build`와 [패키징](distribution.md)을 다시 실행하세요. `Application assets too large`는 개별 파일이 한도 이하여도 발생합니다. `dist/app.json`의 `assets` 목록에서 큰 폰트와 미디어, 소스 맵부터 확인하세요.

구현은 `sdk/project.mjs`, `sdk/build.mjs`, `sdk/backend-build.mjs`, `src/assets.rs`에 있습니다.
