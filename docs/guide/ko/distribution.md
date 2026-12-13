# 패키징과 배포

`dist/`에는 컴파일한 앱이 들어 있습니다. 다른 컴퓨터에서 실행하려면 `weber package`로 앱과 런타임, 필요한 라이브러리를 같은 폴더에 모은 뒤 폴더 전체를 전달하세요.

## Linux 패키지 만들기

[생성한 프로젝트](cli.md) 루트에서 아래 명령을 실행합니다. 첫 명령은 타입 검사와 앱 빌드를 거쳐 `package/`를 만듭니다. 두 번째 명령은 번들에 포함된 호스트로 앱을 여는 방법입니다.

```bash
npm run package
./package/weber --app ./package/application
```

기본 호스트의 `appExecutableProtocol`이 `1`이면 `app-<id>` 이름의 실행 파일로도 바로 열 수 있습니다. 예를 들어 ID가 `dev.example.hello-weber`라면 `./package/app-dev.example.hello-weber`를 실행하세요. 번들 안의 `APPLICATION.txt`에 실제 명령이 기록됩니다.

| 경로 | 내용 |
| --- | --- |
| `application/app.json` | [앱 매니페스트](config.md)와 같은 폴더에 검증된 에셋, 선택적 백엔드와 네이티브 유닛이 있습니다. |
| `weber`, `lib/` | 공용 호스트와 런타임 전용 라이브러리입니다. |
| `manifest.json` | 런타임 빌드 정보, 파일 해시, 선택적 `applicationExecutable`이 들어 있습니다. |
| `<id>.desktop` | Linux에서 현재 패키지 위치를 가리키는 데스크톱 항목입니다. |
| `README.txt`, `notices/`, `patches/` | 런타임 설명과 고지문, 패치입니다. 폴더를 이동할 때 함께 유지하세요. |

> **출력 폴더는 빌드 전용으로 사용하세요**
>
> 기본 빌드는 `app.json`, Linux 패키지는 `manifest.json`이 있는 기존 출력 폴더를 통째로 교체합니다. 개인 파일은 다른 곳에 두세요. 비어 있지 않은 폴더에 해당 표시 파일이 없으면 작업을 거부합니다. 패키지 출력과 입력 앱 폴더는 서로 포함할 수 없습니다.

## 실행 파일과 데스크톱 항목

프로젝트 루트에서 실행 파일의 이름을 고르고 새 데스크톱 항목을 만드는 예입니다. 마지막 줄은 출력 파일이 없을 때만 성공합니다.

```bash
npm run build
./node_modules/.bin/weber package dist package --executable-name hello-weber
./node_modules/.bin/weber launcher package hello-weber.desktop
```

- 실행 파일 이름은 ASCII 영숫자, `_`, `-`, `.` 중 1~240자로 작성하되 첫 글자에 `.`을 쓰지 마세요. `weber`, `weber-servo`, `application`, `lib`, `notices`, `patches`, `manifest.json`, `README.txt`, `APPLICATION.txt`는 예약되어 있습니다. Linux에서는 `<id>.desktop`과의 충돌도 거부합니다.
- `launcher`는 패키지 위치의 절대 경로를 기록합니다. 패키지를 이동했다면 새 파일명으로 다시 생성하세요. 데스크톱 메뉴에 등록하려면 결과를 사용자 애플리케이션 디렉터리에 `<id>.desktop`으로 설치합니다. 기본 위치는 `~/.local/share/applications/`입니다.

## 런타임 탐색 순서

JIT 앱을 빌드할 때는 Weber 호스트가 필요하지 않습니다. `dev`, `run`, `panel`, `package`는 다음 순서로 실행 파일을 찾습니다.

1. `WEBER_HOST`를 지정하면 해당 파일을 사용합니다. 런타임 디렉터리 대신 그 안의 `weber` 실행 파일을 지정하세요.
2. JIT에서는 앱 쪽에서 먼저, 이어서 SDK 쪽에서 설치된 런타임 패키지를 찾습니다. `dev`는 명시한 프로젝트에서, 나머지 명령은 현재 디렉터리에서 검색을 시작합니다. 플랫폼별 `@hunter2030zero/weber-runtime-<os>-<arch>`와 기존 `@weber/runtime-<os>-<arch>` 이름을 지원합니다.
3. 소스 체크아웃에서는 `target/package/weber/weber` 등 준비된 호스트와 개발 빌드 경로도 확인합니다. AOT는 이 단계까지 호환 호스트가 필요합니다.
4. JIT에서는 지원 대상으로 인식한 OS와 CPU의 버전별 캐시를 검사합니다. 폴더가 없으면 SDK와 같은 버전의 패키지를 npm에서 설치합니다. 예를 들어 Linux x64용 패키지는 `@hunter2030zero/weber-runtime-linux-x64@0.6.0-alpha.5`입니다. 설정한 레지스트리에 패키지가 있어야 합니다.

`WEBER_CACHE_DIR`로 캐시 루트를 바꿀 수 있습니다. Linux 기본값은 절대 경로인 `$XDG_CACHE_HOME/weber` 또는 `~/.cache/weber`입니다. 그 아래 `runtimes/hunter2030zero/linux-x64/0.6.0-alpha.5/`처럼 스코프, 플랫폼, 버전별로 구분합니다. Windows는 `%LOCALAPPDATA%/Weber/Cache`, macOS는 `~/Library/Caches/Weber`를 기본으로 사용합니다.

## 호스트 호환성 확인

`WEBER_HOST`를 지정했다면 아래 명령으로 앱을 열지 않고 호스트의 빌드 정보를 확인할 수 있습니다.

```bash
"$WEBER_HOST" --build-info
```

| 증상 | 확인할 사항 |
| --- | --- |
| `Could not install` | 레지스트리에서 해당 플랫폼과 SDK 버전 패키지를 제공하는지 확인하거나 준비된 호스트를 지정하세요. |
| `Invalid Weber runtime cache` | 불완전한 캐시는 자동으로 덮어쓰지 않습니다. 오류가 가리키는 버전 디렉터리만 다른 위치로 옮기고 다시 실행하세요. |
| `Application file hash mismatch` | `dist`를 직접 수정했다면 소스에서 다시 빌드하세요. |
| `Runtime file hash mismatch` | 런타임과 함께 제공된 `manifest.json`, 실행 파일, 라이브러리가 같은 빌드인지 확인하세요. |
| 호스트 프로토콜 오류 | 패키징에는 `appIntegrationProtocol: 1`이 필요합니다. 백엔드는 종류에 따라 `bunBackendProtocol: 1` 또는 `nativeBackendProtocol: 1`을 요구합니다. |

설치형 SDK로 패키징하려면 `manifest.json`이 포함된 런타임 번들이 필요합니다. 소스 체크아웃에서는 단독 바이너리로도 `scripts/package.py`를 통해 번들을 준비할 수 있습니다. 이 경우 Linux에서 `patchelf`가 필요하고 `WEBER_PYTHON`으로 Python 실행 파일을 지정할 수 있습니다.

## 로컬 npm 아카이브

준비된 JIT 호스트가 `target/package/weber/weber`에 있을 때 저장소 루트에서 아래 명령을 실행하면 npm에 게시하지 않고 배포용 파일을 만듭니다.

```bash
node scripts/npm-release.mjs target/package/weber/weber
node -p "require('./target/npm/release.json').packages.map(p => p.file)"
```

`target/npm/`에 SDK, 현재 플랫폼용 런타임, 프로젝트 생성기의 `.tgz` 파일과 `release.json`이 생성됩니다. `WEBER_SDK_SPEC`을 `file:`로 시작하는 SDK 아카이브 경로로 설정하고 `init`을 실행하면 생성된 `@weber/sdk` 의존성이 해당 아카이브를 사용합니다. 다른 컴퓨터로 프로젝트를 옮길 때 파일 경로도 확인하세요.

## 배포 대상

Linux x64와 Wayland가 현재 검증 기준입니다. 대상 컴퓨터에도 호환되는 glibc 로더, GPU·EGL·Wayland 드라이버와 폰트가 필요합니다. 배포 전에 다른 위치로 복사한 번들에서 실행, 창 닫기, 저장과 재시작을 직접 확인하세요.

Windows와 macOS 경로는 실험 단계입니다. Windows에서는 실행 파일에 `.exe`가 붙고 macOS에서는 `.app` 번들 안에 `Contents/MacOS`와 `Contents/Resources/application`이 생성됩니다. 패키징은 현재 운영체제에 맞는 호스트를 요구합니다.

구현은 `sdk/runtime-install.mjs`, `sdk/runtime-package.mjs`, `sdk/toolchain.mjs`, `sdk/build.mjs`, `sdk/launcher.mjs`, `scripts/npm-release.mjs`에 있습니다.
