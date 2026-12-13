# CLI와 프로젝트 생성

`weber`는 소스 프로젝트를 만들고 검사한 뒤, 앱을 빌드하고 데스크톱에서 실행할 수 있는 패키지로 묶습니다. 각 명령이 어떤 디렉터리를 읽는지 먼저 확인하세요.

## 명령 실행하기

저장소 루트에서는 `node sdk/cli.mjs`로 CLI를 실행합니다. 새 프로젝트에서는 의존성을 설치한 뒤 `npm run` 스크립트 또는 `./node_modules/.bin/weber`를 사용합니다. 아래 명령은 Linux 기준입니다.

```bash
node sdk/cli.mjs --help
node sdk/cli.mjs init ../hello-weber dom
cd ../hello-weber
npm install
npm run check
npm run build
npm start
```

`init`의 대상 디렉터리는 **아직 존재하지 않아야** 합니다. 이미 만든 앱이라면 `cd`부터 진행하세요. 마지막 명령은 빌드된 앱을 현재 [런타임](distribution.md)에서 엽니다. 소스 변경을 바로 보려면 `npm run dev`를 사용하세요.

사용하는 npm 레지스트리에 생성기와 SDK가 있다면 소스 체크아웃 없이 아래 명령으로 새 프로젝트를 만들 수도 있습니다. 마지막 `--` 뒤의 옵션은 생성기에 전달됩니다. 런타임이 준비되어 있어야 앱 실행과 패키징까지 진행할 수 있습니다.

```bash
npm create @hunter2030zero/weber-app@0.6.0-alpha.5 hello-react -- react
cd hello-react
npm install
npm run build
```

## 명령어 목록

`PROJECT`는 `weber.json`이 있는 소스 폴더, `APPLICATION`은 `app.json`이 있는 빌드 폴더, `PACKAGE`는 호스트와 `application/`이 함께 있는 배포 폴더입니다. 명시한 상대 경로는 명령을 실행한 디렉터리에서 해석합니다. 대괄호는 생략 가능한 인수를 뜻합니다.

| 명령 | 동작과 주의점 |
| --- | --- |
| `weber init PROJECT [TEMPLATE] [--backend TYPE]` | 템플릿과 설정을 생성합니다. 기본 템플릿은 `solid`이고 `TYPE`은 `bun` 또는 `native`입니다. 의존성 설치는 별도입니다. |
| `weber dev PROJECT` | 로컬 Vite 서버와 SpiderMonkey 호스트를 시작합니다. 백엔드를 지정했다면 시작할 때 한 번 빌드합니다. |
| `weber check PROJECT` | [프레임워크별 타입 검사](frameworks.md)를 실행합니다. 앱 메타데이터나 백엔드 빌드 성공 여부는 `build`에서 확인합니다. |
| `weber build PROJECT [OUTPUT] [--aot]` | 타입 검사 후 앱을 `PROJECT/dist` 또는 지정한 경로에 만듭니다. 기본은 웹 번들입니다. |
| `weber run APPLICATION [--web]` | 기존 빌드를 엽니다. 이중 빌드에서 `--web`은 SpiderMonkey 경로를 선택합니다. |
| `weber panel APPLICATION` | Linux에서 `layer-shell` 기능을 포함한 호스트로 JIT 전용 앱을 Wayland 패널로 실행합니다. |
| `weber package APPLICATION OUTPUT [--executable-name NAME]` | 빌드된 앱과 현재 플랫폼의 런타임을 다른 디렉터리에 함께 복사합니다. |
| `weber launcher PACKAGE OUTPUT.desktop` | Linux에서 새 데스크톱 항목을 생성합니다. 기존 파일을 덮어쓰거나 메뉴에 등록하지 않습니다. |

명령 없이 실행하거나 `--help`를 주면 사용법을 출력합니다. `init --help`와 `init -h`도 지원합니다. 인수 오류나 하위 명령 실패 시 오류 메시지를 표준 오류에 쓰고 종료 코드 `1`을 반환합니다.

## 템플릿 선택하기

| 템플릿 | 시작점 | 기본 백엔드 |
| --- | --- | --- |
| `solid` | Solid 카운터 | 없음 |
| `dom` | 기본 DOM과 TypeScript로 만든 메모 목록 | 없음 |
| `react`, `vue`, `svelte`, `angular` | 각 프레임워크의 컴포넌트와 Vite 설정 | 없음 |
| `node` | Solid와 백엔드 호출 | Bun 필수 |
| `native` | DOM과 Rust 카운터 | 네이티브 필수 |
| `windows` | 여러 창과 시계 이벤트를 쓰는 Solid 앱 | Bun |
| `shell` | DOM과 Hyprland 연동 | Bun |
| `notes`, `workbench` | Solid 기반 메모 앱과 작업 공간 예제 | 없음 |

`node`와 `native`는 서로 다른 백엔드로 바꿔 생성할 수 없습니다. 다른 템플릿에 `--backend`를 주면 해당 예제의 `backend/` 파일을 복사하고 `weber.json`을 갱신합니다. UI 호출 코드는 그대로이므로 `shell`이나 `windows`처럼 이미 백엔드가 있는 앱에는 기본 구성을 유지하세요.

## npm 스크립트와 AOT

생성된 `package.json`의 `dev`, `check`, `build`는 각각 같은 이름의 명령에 `.`을 전달합니다. `npm start`는 `weber run dist`만 실행합니다. `npm run package`는 빌드를 다시 실행한 뒤 `weber package dist package`를 호출합니다. 실행 파일의 이름까지 지정하려면 프로젝트 루트에서 다음처럼 두 단계를 직접 실행하세요.

```bash
npm run build
./node_modules/.bin/weber package dist package --executable-name hello-weber
./package/hello-weber
```

`solid`, `dom`, `node`, `windows`, `notes`, `workbench`에는 `build:aot`와 `package:aot` 스크립트도 생성됩니다. 실험적 `--aot`에는 Linux 소스 체크아웃, Static Hermes 도구, 호환 호스트가 필요합니다. 웹 번들과 네이티브 유닛을 함께 만듭니다. `run --web`을 선택해도 로드할 때 네이티브 ABI를 검사하므로 JIT 전용 호스트에서는 기본 옵션으로 다시 빌드하세요.

## 프로젝트 생성 API

Node.js 도구에서 `@hunter2030zero/weber-sdk/init`를 직접 불러올 수 있습니다. 생성된 앱의 로컬 의존성 이름은 `@weber/sdk`이므로 그 앱 안에서 만든 도구는 `@weber/sdk/init`를 사용합니다.

```js
import { initArguments, initFromArgs } from '@hunter2030zero/weber-sdk/init';

try {
  await initFromArgs(process.argv.slice(2), `Usage: make-app ${initArguments}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
```

- `initArguments`는 문자열 `PROJECT [TEMPLATE] [--backend bun|native]`입니다.
- `initFromArgs(args, usage)`는 명령 이름을 제외한 문자열 배열과 사용법 문자열을 받아 `Promise<void>`를 반환합니다. 첫 인수가 `-h` 또는 `--help`이면 사용법을 출력하고 파일을 만들지 않습니다.
- 인수 형식이 잘못되면 `Error(usage)`로 거부합니다. 알 수 없는 템플릿, 기존 경로, 파일 시스템 오류는 각각의 오류를 전달합니다. 도중에 실패했다면 생성된 파일을 확인한 뒤 새 경로로 다시 시도하세요.

구현은 `sdk/cli.mjs`, `sdk/init.mjs`, `sdk/project.mjs`, `create-app/cli.mjs`에 있습니다. 다음으로 [프로젝트 설정](config.md)과 [패키징](distribution.md)을 확인하세요.
