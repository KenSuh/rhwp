// 도장 배치(`seal-place`) — 부모 창이 보낸 도장 그림을 사용자가 누른 자리에 넣고 결과를 알린다.
import type { EventBus } from '@/core/event-bus';
import type { InputHandler } from '@/engine/input-handler';
import type { ImagePlacementFinished } from '@/engine/input-handler-table';
import type { EmbedLegacyMethod } from './runtime.ts';

const MAX_SEAL_BYTES = 10 * 1024 * 1024;
/** 배치하지 않고 떠난 요청을 잊는 시간. */
const PENDING_TTL_MS = 120_000;

export interface SealImage {
  data: Uint8Array;
  ext: string;
  naturalWidth: number;
  naturalHeight: number;
  fileName: string;
}

function readBytes(value: unknown): Uint8Array | null {
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  if (ArrayBuffer.isView(value)) return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
  if (Array.isArray(value) && value.every((item) => Number.isInteger(item) && item >= 0 && item <= 255)) {
    return new Uint8Array(value);
  }
  return null;
}

function readSize(params: Record<string, unknown>, key: 'naturalWidth' | 'naturalHeight'): number {
  const value = params[key];
  if (typeof value === 'number' && Number.isFinite(value) && value > 0) return value;
  throw new Error(`SEAL_PLACE_${key.toUpperCase()}_INVALID`);
}

/** 부모 창이 보낸 값을 검사한다. 틀리면 `SEAL_PLACE_*` 부호를 메시지로 던진다. */
export function parseSealImage(params: unknown): SealImage {
  if (params === null || typeof params !== 'object') throw new Error('SEAL_PLACE_PARAMS_INVALID');
  const fields = params as Record<string, unknown>;
  if (Array.isArray(fields.data) && fields.data.length > MAX_SEAL_BYTES) {
    throw new Error('SEAL_PLACE_BYTES_TOO_LARGE');
  }
  const data = readBytes(fields.data);
  if (!data || data.byteLength === 0) throw new Error('SEAL_PLACE_BYTES_INVALID');
  if (data.byteLength > MAX_SEAL_BYTES) throw new Error('SEAL_PLACE_BYTES_TOO_LARGE');
  const ext = typeof fields.ext === 'string' ? fields.ext.toLowerCase().replace(/^\./, '') : '';
  if (!/^(png|jpe?g|gif|bmp|webp)$/.test(ext)) throw new Error('SEAL_PLACE_EXT_INVALID');
  return {
    data,
    ext,
    naturalWidth: readSize(fields, 'naturalWidth'),
    naturalHeight: readSize(fields, 'naturalHeight'),
    fileName: typeof fields.fileName === 'string' && fields.fileName ? fields.fileName : `seal.${ext}`,
  };
}

/** `seal-place` 메서드를 만든다. 응답은 배치 시작을, 뒤따르는 `seal-placed` 는 배치 완료를 뜻한다. */
export function createSealPlaceMethod(deps: {
  eventBus: Pick<EventBus, 'on'>;
  getInputHandler: () => Pick<InputHandler, 'enterImagePlacementMode'> | null;
}): EmbedLegacyMethod {
  const pending = new Map<string, (message: Record<string, unknown>) => void>();
  deps.eventBus.on('image-placement-finished', (payload) => {
    const { requestId, position } = payload as ImagePlacementFinished;
    if (requestId === undefined) return;
    const notify = pending.get(requestId);
    pending.delete(requestId);
    notify?.({ type: 'seal-placed', id: requestId, result: { position } });
  });

  return ({ id, params, notify }) => {
    if (typeof id !== 'string' || id.length === 0) throw new Error('SEAL_PLACE_ID_INVALID');
    const editor = deps.getInputHandler();
    if (!editor) throw new Error('SEAL_PLACE_EDITOR_UNAVAILABLE');
    const seal = parseSealImage(params);
    pending.set(id, notify);
    setTimeout(() => { if (pending.get(id) === notify) pending.delete(id); }, PENDING_TTL_MS);
    editor.enterImagePlacementMode(
      seal.data, seal.ext, seal.naturalWidth, seal.naturalHeight, seal.fileName, id,
    );
    return { state: 'placement_started' };
  };
}
