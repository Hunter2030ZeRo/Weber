# 백엔드 API

화면에서 앱의 [Bun](bun.md) 또는 [네이티브](native.md) 프로세스에 작업을 요청합니다. 같은 앱 인스턴스의 창들은 백엔드 하나를 공유하고, 각 응답은 요청한 창에만 전달됩니다.

```ts
import { invoke, invokeBlob, subscribe } from '@weber/sdk/backend';
```

| 필요한 작업 | API | 끝나는 시점 |
| --- | --- | --- |
| 카운터 값 한 번 읽기 | `invoke` | 결과 하나를 받거나 Promise가 거부될 때 |
| 변화를 계속 받기 | `subscribe` | 백엔드가 전송을 끝내거나, 오류가 나거나, 구독을 해제할 때 |
| 바이너리 스냅샷 읽기 | `invokeBlob` | `ArrayBuffer` 하나와 전송 정보를 받을 때 |

`weber init`으로 만든 앱에서는 위 경로를 사용합니다. 로컬 SDK 또는 `@hunter2030zero/weber-sdk` 패키지를 `@weber/sdk`라는 이름으로 설치하기 때문입니다. 먼저 `weber.json`에 `backend`를 설정하세요. 일반 브라우저에서 Vite 주소만 열면 백엔드와 연결되지 않습니다.

## 메서드 이름과 값

이름은 영문자로 시작하는 ASCII 1~128자입니다. 그 뒤에는 영문자, 숫자, 밑줄, 마침표, 하이픈을 쓸 수 있습니다. 마침표도 이름의 일부입니다. Bun에서 `'counter.read'`를 호출하려면 내보낸 객체에 정확히 그 이름의 함수가 있어야 합니다.

```ts
export type BackendValue =
  | null | boolean | number | string
  | BackendValue[] | { [key: string]: BackendValue };
export interface InvokeOptions { timeoutMs?: number }
export interface SubscriptionOptions {
  onError?(error: Error): void;
  onEnd?(): void;
}
export type BulkTransport = 'pipe' | 'shared' | 'file';
export interface BulkReply {
  bytes: ArrayBuffer;
  transport: BulkTransport;
  ipcMicros: number;
}
```

JSON으로 표현할 수 있는 단순한 값만 전달하세요. 숫자는 유한해야 합니다. 객체 안의 `undefined`, 함수, 심벌, BigInt, 순환 참조, 무한대와 NaN은 직렬화할 수 없습니다. 날짜와 큰 정수 ID는 문자열로 변환하세요. 타입 인수 `T`는 TypeScript에 기대하는 형태를 알려 줍니다. 실제 응답의 형태가 중요하면 런타임에도 검사하세요.

## invoke()

결과 하나가 필요할 때 사용합니다. 다음 예제는 [네이티브 카운터](native.md)의 메서드를 호출합니다.

```ts
declare function invoke<T extends BackendValue = BackendValue>(
  method: string, params?: BackendValue, options?: InvokeOptions
): Promise<T>;
```

```ts
import { invoke } from '@weber/sdk/backend';

async function readCount() {
  const value = await invoke('counter.read', null, { timeoutMs: 2000 });
  if (typeof value !== 'number') throw new TypeError('Expected a number');
  return value;
}
```

- `params`의 기본값은 `null`입니다. 세 번째 인수만 설정하려면 두 번째 자리에 `null`을 넣으세요.
- `timeoutMs`의 기본값은 30,000이며 범위는 1~60,000ms입니다. 대기 중인 호출이 있을 때 SDK가 8ms 간격으로 폴링을 예약하며, 다음 폴링이 실행될 때 만료 여부를 확인합니다.
- 시간이 초과되면 SDK가 취소를 요청하고 `BackendTimeoutError`로 Promise를 거부합니다. 그 전에 변경이 이미 적용됐을 수 있습니다. 증가 요청을 다시 보낼지 판단하기 전에 값을 다시 읽으세요.

## subscribe()

화면을 마운트할 때 한 번 구독하고, 반환된 함수를 보관했다가 정리 시 호출하세요. 구독에는 시간 제한 옵션이 없습니다.

```ts
declare function subscribe<T extends BackendValue = BackendValue>(
  method: string, params: BackendValue, next: (value: T) => void,
  options?: SubscriptionOptions
): () => void;
```

```ts
import { subscribe } from '@weber/sdk/backend';

function watchCount(output: HTMLElement) {
  return subscribe<number>('counter.watch', null, value => {
    output.textContent = String(value);
  }, {
    onEnd: () => { output.textContent = 'Stopped'; },
    onError: error => { output.textContent = error.message; },
  });
}

// In mount(root), after creating an output element:
// const stop = watchCount(output);
// return () => stop();
```

- `params`는 필수입니다. 입력이 없으면 `null`을 사용하세요. 콜백이 없거나 이름이 잘못됐거나 연결할 수 없으면 등록할 때 **동기적으로** 예외가 발생할 수 있습니다.
- `next`는 각 이벤트의 값을 받습니다. 초기값을 보낼지는 백엔드가 결정합니다. 새 이벤트가 오면 호스트가 UI를 깨웁니다. SDK는 콜백에서 던진 예외를 콘솔에 기록하고 비동기 콜백의 완료를 기다리지 않습니다.
- 정상 종료 시 `onEnd()`를 인수 없이 호출합니다. 실패 시에는 `onError(error)`를 호출합니다. 구독 메서드의 최종 반환값은 전달되지 않으므로 마지막 값도 이벤트로 보내세요.
- `stop()`은 로컬 리스너를 제거하고 취소를 요청합니다. 여러 번 호출해도 한 번만 동작하며 직접 취소하면 `onEnd`가 호출되지 않습니다. 창이 닫히면 그 창의 대기 중인 작업도 취소됩니다.

## invokeBlob()

`bulk: 1`을 지원하는 네이티브 백엔드에서 최대 32MiB를 읽습니다. 같은 요청을 다시 해도 부작용이 없는 **멱등** 메서드만 사용하세요. 빌드 후 `npm start`로 실행하거나 패키징한 앱의 웹 UI에서 사용합니다. Vite 개발 서버, 기본 Bun 실행기, 수정하지 않은 카운터 예제는 이 확장을 제공하지 않습니다.

```ts
declare function invokeBlob(
  method: string, params?: BackendValue,
  options?: InvokeOptions & { transport?: BulkTransport }
): Promise<BulkReply>;
```

```ts
import { invokeBlob } from '@weber/sdk/backend';

// Your native backend must implement snapshot.read.
async function readSnapshot() {
  const reply = await invokeBlob('snapshot.read', null, { transport: 'shared' });
  console.log(reply.transport, reply.ipcMicros, reply.bytes.byteLength);
  return new Uint8Array(reply.bytes);
}
```

`params`는 기본적으로 `null`이며 기본 전송 방식은 `shared`입니다. 임시 파일 스냅샷은 `file`, 파이프를 통한 직접 전송은 `pipe`를 지정합니다. 실제 사용한 방식은 `reply.transport`에 있습니다. 호스트가 `BackendMappingError`로 매핑을 거부하면 SDK가 `pipe`로 메서드를 다시 호출할 수 있습니다. 각 호출과 그 뒤의 데이터 가져오기에는 시간이 따로 적용됩니다.

`ipcMicros`는 호스트가 요청을 만든 시점부터 데이터를 받은 시점까지 걸린 마이크로초입니다. 백엔드 작업 시간은 포함하고, 이후의 데이터 가져오기, JavaScript 디코딩, 렌더링 시간은 제외합니다. 송신 측 구현은 [IPC와 바이너리 프레임](ipc.md)을 참고하세요.

## 실패 처리

| 증상 또는 오류 이름 | 확인할 사항 |
| --- | --- |
| `TypeError` 또는 `RangeError` | JSON과 시간 제한을 확인하고 직렬화한 요청 전체를 UTF-16 코드 단위 16,000개 이내로 줄이세요. |
| `This application has no backend connection` | `weber.json`을 확인하고 다시 빌드한 뒤 Weber에서 실행하세요. |
| `BackendAccessError` | 호스트가 접근을 거부했습니다. 활성 상태인 앱의 최상위 문서에서 호출하세요. |
| `BackendError` | `error.message`를 읽고 프로세스, 메서드 이름, 대기열을 확인하세요. 모든 창을 합해 구독은 최대 64개, 구독을 포함한 대기 요청은 최대 128개입니다. |
| `BackendTimeoutError` | 재시도하기 전에 작업이 끝났는지 확인하세요. |
| `BackendOverflowError` | 이벤트 크기나 빈도를 줄이세요. 다시 구독하고 최신 상태를 요청하세요. |
| `BackendBulkBusy` | 이전 전송이 끝난 뒤 요청하세요. 모든 창이 전송 슬롯 하나를 공유합니다. |
| `Backend bulk replies unavailable` | 앱 실행 방식과 백엔드의 시작 응답을 확인하세요. |

앱 메서드가 자체 오류 이름과 메시지를 반환할 수도 있습니다. Promise 거부와 구독 오류를 각각 처리하세요. 연결이 끊겨도 백엔드가 자동으로 재시작되거나 요청이 재전송되지는 않습니다. 구현은 `sdk/backend.ts`, `src/backend.rs`, `src/host.rs`에서 확인할 수 있습니다.
