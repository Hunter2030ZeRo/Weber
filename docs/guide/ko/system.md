# 시스템과 데스크톱 연동

`@weber/sdk/system`으로 디스플레이 정보를 읽고, 외부 앱으로 링크를 열고, 데스크톱 알림을 보낼 수 있습니다. 먼저 캐시된 플랫폼 기능 목록을 보고 어떤 동작을 제공할지 결정하세요.

## 시스템 정보 조회와 갱신

| 메서드 | 동작 |
| --- | --- |
| `getSystemInfo(): Readonly<SystemInfo>` | 호스트가 보관한 현재 스냅샷을 동기식으로 읽습니다. 반환값은 읽기 전용입니다. |
| `refreshSystemInfo(): Promise<Readonly<SystemInfo>>` | Weber 창이 없는 디스플레이까지 다시 조회합니다. SDK는 최대 3초 동안 기다립니다. |
| `onSystemChanged(listener: (info: Readonly<SystemInfo>) => void): () => void` | 초기 스냅샷과 이후 변경 사항을 받습니다. 반환된 함수를 호출하면 구독을 해제합니다. |

[첫 번째 앱](first-app.md)의 `src/main.ts`에서 아래 예제를 실행할 수 있습니다.

```ts
import { defineApp } from '@weber/runtime';
import { getSystemInfo, onSystemChanged, refreshSystemInfo } from '@weber/sdk/system';

defineApp({
  mount(root) {
    const summary = document.createElement('output');
    const refresh = document.createElement('button');
    refresh.textContent = 'Refresh displays';
    root.append(summary, refresh);

    function render(info: ReturnType<typeof getSystemInfo>) {
      summary.textContent = info.displays.map(display => {
        const hz = display.refreshMilliHertz;
        const rate = hz === null ? '' : ' @ ' + hz / 1000 + ' Hz';
        return (display.name ?? 'Display') + ' ' + display.width + '×' + display.height + rate;
      }).join(', ');
    }

    const stop = onSystemChanged(render);
    refresh.onclick = () => refreshSystemInfo().then(render).catch(console.error);
    return stop;
  }
});
```

창 크기, 포커스, 위치, 테마, 배율이 바뀌면 캐시가 갱신될 수 있습니다. [창 상태 구독](window.md)을 공유하며 빠르게 이어지는 변경을 모아서 보내고 동일한 시스템 스냅샷은 생략합니다. 테마만 바뀌면 시스템 스냅샷은 그대로일 수 있습니다. 특정 창의 테마를 추적하려면 `onWindowsChanged`에서 `WindowInfo.theme`을 확인하세요.

## SystemInfo와 DisplayInfo

`SystemInfo.os`와 `architecture`는 호스트 빌드의 운영체제와 아키텍처를 나타내는 문자열입니다. 예를 들어 `linux`와 `x86_64`가 있습니다. `displays`는 최대 32개의 `DisplayInfo`를 담은 읽기 전용 배열이며 비어 있을 수도 있습니다.

| 디스플레이 필드 | 의미 |
| --- | --- |
| `name` | 최대 64자의 문자열 또는 `null`입니다. 영구적인 고유 ID로 사용하지 마세요. |
| `width`, `height` | 물리 픽셀 단위의 디스플레이 크기입니다. 둘 다 숫자입니다. |
| `x`, `y` | 데스크톱 배치에서의 위치를 나타내는 숫자입니다. Wayland에서 이 좌표로 창 위치를 직접 지정할 수는 없습니다. |
| `scaleFactor` | 배율입니다. 예를 들어 2이면 각 축에서 논리 픽셀 하나가 물리 픽셀 두 개에 해당합니다. |
| `refreshMilliHertz` | 밀리헤르츠 단위의 주사율 또는 `null`입니다. 1,000으로 나누면 헤르츠가 됩니다. |

읽기 전용 `capabilities` 객체에는 9개의 불리언 필드가 있습니다. 아래는 Linux 백엔드가 보고하는 값입니다. 실제 실행 환경에는 포털이나 알림 서비스가 없을 수도 있습니다.

| Linux 값 | 필드 |
| --- | --- |
| `true` | `minimize`, `decorations`, `drag`, `externalUrl`, `notifications` |
| `false` | `restoreMinimized`, `visibility`, `absolutePosition`, `alwaysOnTop` |

## openExternal(url, options?)

`openExternal(url: string, options?: SystemOptions & { ask?: boolean }): Promise<true | null>`은 URL 처리를 데스크톱에 넘깁니다. 호출한 창에 포커스가 있어야 합니다. `ask`의 기본값은 `false`입니다. Linux 포털에 앱 선택을 요청하려면 `true`로 설정하세요.

```ts
import { getSystemInfo, openExternal } from '@weber/sdk/system';

const link = document.createElement('button');
link.textContent = 'Open Weber repository';
link.disabled = !getSystemInfo().capabilities.externalUrl;
link.onclick = async () => {
  try {
    const opened = await openExternal('https://github.com/Hunter2030ZeRo/Weber', {
      ask: true
    });
    if (opened === null) console.info('Chooser cancelled');
  } catch (error) {
    console.error('Could not hand off URL', error);
  }
};
document.body.append(link);
```

Linux에서는 포털이 요청을 성공적으로 처리하면 `true`, 사용자가 취소하면 `null`을 반환합니다. 요청이 성공해도 외부 앱에서 페이지 로딩을 마쳤는지는 알 수 없습니다.

- 호스트가 있는 `http` 또는 `https` 절대 URL이나 수신자가 있는 `mailto`를 사용하세요. Linux 한도는 8,192 UTF-8바이트입니다. 제어 문자나 URL에 포함된 사용자 이름·비밀번호는 거부됩니다.
- 문자열이 아닌 값을 넘기면 `TypeError`로 거부됩니다. `file:` 같은 미지원 스킴, 포커스 부재, 포털 오류는 `NativeError`로 전달될 수 있습니다. 로컬 문서는 [텍스트 파일](files.md) API로 여세요.

## 알림 표시와 닫기

`showNotification(title: string, body?: string, options?: SystemOptions): Promise<NotificationHandle>`은 일반 텍스트로 데스크톱 알림을 요청합니다. 본문 기본값은 `''`입니다. 변경할 수 없는 핸들에는 `readonly id: number` 필드 하나가 있습니다. 알림을 만든 창에서 반환된 핸들을 보관하세요.

`dismissNotification(notification: NotificationHandle): Promise<void>`은 알림을 닫도록 요청합니다. Linux에서는 같은 알림을 다시 닫거나 만료된 핸들 또는 다른 창의 핸들을 사용하면 `Unknown notification` 오류가 발생할 수 있습니다.

```ts
import { showNotification, dismissNotification } from '@weber/sdk/system';

async function announceExport() {
  const alert = await showNotification('Export ready', 'Report saved');
  const dismiss = document.createElement('button');
  dismiss.textContent = 'Dismiss';
  dismiss.onclick = async () => {
    dismiss.remove();
    try {
      await dismissNotification(alert);
    } catch (error) {
      console.warn('Dismiss failed', error);
    }
  };
  document.body.append(dismiss);
  setTimeout(() => dismiss.remove(), 10_000);
}
announceExport().catch(console.error);
```

Linux에서 제목은 1~256 UTF-8바이트, 본문은 최대 4,096 UTF-8바이트입니다. 둘 다 NUL을 포함할 수 없습니다. 호스트는 창마다 최대 8개, 전체 최대 64개의 알림을 추적합니다. 10초 동안 표시하도록 요청하지만 실제 표시 여부와 시간은 데스크톱이 결정합니다. 핸들은 30초 후 만료되고 다음 서비스 작업 때 정리됩니다. 창을 닫거나 다른 문서로 이동해도 정리를 요청합니다.

## 취소와 서비스 한도

`SystemOptions`에는 `signal?: AbortSignal`이 있습니다. `openExternal`이나 `showNotification`에 신호를 넘기고 대기 중에 `controller.abort()`를 호출하면 `AbortError`로 거부됩니다. 알림을 닫을 때는 신호를 받지 않습니다. 데스크톱에 이미 전달된 작업은 취소하거나 제한 시간이 지나도 되돌릴 수 있다고 보장할 수 없습니다.

Linux에서는 URL 요청과 알림 작업을 별도의 작업 스레드가 처리하며 각각 미완료 요청을 최대 8개까지 받습니다. 활성 URL 포털 요청은 30초가 지나면 만료됩니다. SDK에서 외부 URL 열기, 알림 표시, 알림 닫기의 제한 시간은 각각 큐 대기 시간을 포함해 35초입니다.

관련 코드는 `sdk/system.ts`, `src/host.rs`, `src/native.rs`, `src/platform/linux/mod.rs`, `src/platform/linux/system.rs`에서 확인할 수 있습니다.
