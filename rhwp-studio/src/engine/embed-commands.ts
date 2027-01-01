// 임베드 호스트가 표·그림 spec 을 한 번에 넣는 커맨드 — 되돌리기는 스냅샷 한 쌍으로 한다. 본문과 셀 안을 모두 받는다.
import type { WasmBridge } from '@/core/wasm-bridge';
import type { DocumentPosition, CellPathEntry } from '@/core/types';
import type { RollbackOutcome } from '@/core/command-error';
import { SnapshotCommand } from '@/engine/command';
import type { EditCommand } from '@/engine/command';

/** 셀/표 정렬 값 — ParaProperties.alignment 의 부분집합. */
export type EmbedCellAlign = 'left' | 'center' | 'right' | 'justify';

/** 표 삽입 spec — cells[r][c].text + 선택적 정렬·머리글 서식. */
export interface EmbedTableSpec {
  rows?: number;
  cols?: number;
  cells?: ReadonlyArray<ReadonlyArray<{ text?: string; align?: EmbedCellAlign } | undefined>>;
  /** 표 전체 기본 정렬 (셀별 align 이 우선). */
  align?: EmbedCellAlign;
  /** 첫 행 셀 텍스트를 굵게(머리글) 표시. */
  headerRow?: boolean;
}

/** 그림 삽입 spec — binData 만 지원. */
export interface EmbedPictureSpec {
  imageRef: { kind: 'binData'; bytes: Uint8Array; mime: string } | { kind: string };
  /** "auto" = 원본 폭, { mm } = 지정 폭. */
  width?: 'auto' | { mm: number };
  caption?: string;
  altText?: string;
}

/**
 * 삽입 한 번을 스냅샷으로 되돌리고 다시 실행하는 커맨드.
 *
 * 스냅샷은 공용 `SnapshotCommand` 가 맡는다. 히스토리는 명령이 신고한 스냅샷 수로 코어 상한을
 * 지키므로, 따로 저장하고 신고하지 않으면 코어가 아직 쓰는 스냅샷을 밀어낸다.
 */
abstract class EmbedSnapshotCommand implements EditCommand {
  abstract readonly type: string;
  readonly timestamp = Date.now();
  protected readonly position: DocumentPosition;
  private readonly snapshot: SnapshotCommand;

  constructor(position: DocumentPosition) {
    this.position = { ...position };
    this.snapshot = new SnapshotCommand(
      'embedInsert', this.position, this.position, (wasm) => this.insert(wasm),
    );
  }

  /** 넣은 뒤 캐럿. 엔진이 넣지 않고 거절했으면 `null` 이며 히스토리에 남지 않는다. */
  protected abstract insert(wasm: WasmBridge): DocumentPosition | null;

  execute(wasm: WasmBridge): DocumentPosition { return this.snapshot.execute(wasm); }
  undo(wasm: WasmBridge): DocumentPosition { return this.snapshot.undo(wasm); }
  mergeWith(): null { return null; }
  isNoOp(): boolean { return this.snapshot.isNoOp(); }
  failureRecovery(): RollbackOutcome { return this.snapshot.failureRecovery(); }
  snapshotResourceCount(): number { return this.snapshot.snapshotResourceCount(); }
  discard(wasm: WasmBridge): void { this.snapshot.discard(wasm); }
}

export class EmbedInsertTableCommand extends EmbedSnapshotCommand {
  readonly type = 'InsertTableCommand';

  constructor(position: DocumentPosition, private readonly spec: EmbedTableSpec) {
    super(position);
  }

  protected insert(wasm: WasmBridge): DocumentPosition | null {
    return insertTableSpec(wasm, this.position, this.spec);
  }
}

export class EmbedInsertPictureCommand extends EmbedSnapshotCommand {
  readonly type = 'InsertPictureCommand';

  constructor(position: DocumentPosition, private readonly spec: EmbedPictureSpec) {
    super(position);
  }

  protected insert(wasm: WasmBridge): DocumentPosition | null {
    return insertPictureSpec(wasm, this.position, this.spec);
  }
}

function insertTableSpec(
  wasm: WasmBridge,
  position: DocumentPosition,
  spec: EmbedTableSpec,
): DocumentPosition | null {
  const rows = Math.max(1, Number(spec?.rows ?? spec?.cells?.length ?? 1));
  const cols = Math.max(1, Number(spec?.cols ?? spec?.cells?.[0]?.length ?? 1));
  const cellPath = documentPositionCellPath(position);
  if (position.parentParaIndex !== undefined && cellPath.length > 0) {
    const result = wasm.createTableInCellByPath(
      position.sectionIndex,
      position.parentParaIndex,
      cellPath,
      position.charOffset,
      { rowCount: rows, colCount: cols },
    );
    if (!result?.ok) return null;
    // 표는 캐럿 자리에서 갈라진 문단에 서므로 바깥 셀 문단 번호가 바뀔 수 있다 — 엔진이 준 경로를 쓴다.
    const firstCell = result.cellPath;
    const lastStep = firstCell.length - 1;

    const cells = spec?.cells ?? [];
    for (let r = 0; r < rows; r += 1) {
      for (let c = 0; c < cols; c += 1) {
        const cell = cells[r]?.[c];
        const text = String(cell?.text ?? '').trim();
        const insertedPath = firstCell.map((entry, index) =>
          (index === lastStep ? { ...entry, cellIndex: r * cols + c } : entry));
        const insertedPathJson = JSON.stringify(insertedPath);
        if (text) {
          wasm.insertTextInCellByPath(
            position.sectionIndex,
            position.parentParaIndex,
            insertedPathJson,
            0,
            text,
          );
        }
        const align = cell?.align ?? spec.align;
        if (align) {
          wasm.applyParaFormatInCellByPath(
            position.sectionIndex,
            position.parentParaIndex,
            insertedPathJson,
            JSON.stringify({ alignment: align }),
          );
        }
        if (spec.headerRow && r === 0 && text) {
          wasm.applyCharFormatInCellByPath(
            position.sectionIndex,
            position.parentParaIndex,
            insertedPathJson,
            0,
            text.length,
            JSON.stringify({ bold: true }),
          );
        }
      }
    }

    return {
      ...position,
      cellPath: firstCell,
      controlIndex: firstCell[0].controlIndex,
      cellIndex: firstCell[0].cellIndex,
      cellParaIndex: firstCell[0].cellParaIndex,
      charOffset: 0,
    };
  }

  const result = wasm.createTable(
    position.sectionIndex,
    position.paragraphIndex,
    position.charOffset,
    rows,
    cols,
  );
  if (!result?.ok) return null;

  const paraIdx = result.paraIdx;
  const controlIdx = result.controlIdx ?? 0;
  const cells = spec?.cells ?? [];
  for (let r = 0; r < rows; r += 1) {
    for (let c = 0; c < cols; c += 1) {
      const cell = cells[r]?.[c];
      const text = String(cell?.text ?? '').trim();
      const cellIndex = r * cols + c;
      if (text) {
        wasm.insertTextInCell(
          position.sectionIndex,
          paraIdx,
          controlIdx,
          cellIndex,
          0,
          0,
          text,
        );
      }
      const align = cell?.align ?? spec.align;
      if (align) {
        wasm.applyParaFormatInCell(
          position.sectionIndex,
          paraIdx,
          controlIdx,
          cellIndex,
          0,
          JSON.stringify({ alignment: align }),
        );
      }
      if (spec.headerRow && r === 0 && text) {
        wasm.applyCharFormatInCell(
          position.sectionIndex,
          paraIdx,
          controlIdx,
          cellIndex,
          0,
          0,
          text.length,
          JSON.stringify({ bold: true }),
        );
      }
    }
  }

  return {
    sectionIndex: position.sectionIndex,
    paragraphIndex: paraIdx + 1,
    charOffset: 0,
  };
}

/** 저장 형식의 크기 필드(부호 있는 32비트) 상한. */
const MAX_HWP_UNIT = 0x7fffffff;

function insertPictureSpec(
  wasm: WasmBridge,
  position: DocumentPosition,
  spec: EmbedPictureSpec,
): DocumentPosition | null {
  if (spec?.imageRef?.kind !== 'binData') {
    throw new Error('EmbedInsertPictureCommand는 binData 이미지 삽입만 지원합니다.');
  }
  const { bytes, mime } = spec.imageRef as { kind: 'binData'; bytes: Uint8Array; mime: string };
  const dimensions = readImageDimensions(bytes, mime);
  const widthHwp = resolvePictureWidthHwp(spec.width, dimensions.width);
  const ratio = dimensions.height > 0 && dimensions.width > 0
    ? dimensions.height / dimensions.width
    : 9 / 16;
  const heightHwp = Math.max(1, Math.round(widthHwp * ratio));
  // WASM 경계는 u32 로 감싸므로 넘친 값이 작은 크기로 둔갑하기 전에 거절한다.
  const sizes = [widthHwp, heightHwp, dimensions.width * 75, dimensions.height * 75];
  if (sizes.some((size) => size > MAX_HWP_UNIT)) throw new Error('그림 크기가 너무 큽니다.');
  const ext = imageMimeToExtension(mime);
  const cellPath = documentPositionCellPath(position);
  if (position.parentParaIndex !== undefined && cellPath.length > 0) {
    const result = wasm.insertPictureInCellByPath(
      position.sectionIndex,
      position.parentParaIndex,
      JSON.stringify(cellPath),
      position.charOffset,
      bytes,
      widthHwp,
      heightHwp,
      dimensions.width,
      dimensions.height,
      ext,
      spec.altText || spec.caption || 'AI 생성 이미지',
    );
    if (!result?.ok) return null;
    return {
      ...position,
      charOffset: result.charOffset ?? position.charOffset + 1,
    };
  }

  // 본문 그림은 제 문단에 세우고 캐럿은 그 아래 빈 문단에 둔다. 엔진의 insertPicture 는 떠 있는
  // 그림을 같은 문단에 붙이므로, 문단을 먼저 가르고 글자처럼 취급으로 바꾼다.
  const section = position.sectionIndex;
  let paragraph = position.paragraphIndex;
  if (position.charOffset > 0) {
    wasm.splitParagraph(section, paragraph, position.charOffset);
    paragraph += 1;
  }
  wasm.splitParagraph(section, paragraph, 0);
  if (wasm.getParagraphLength(section, paragraph + 1, true) > 0) {
    wasm.splitParagraph(section, paragraph + 1, 0);
  }
  const result = wasm.insertPicture(
    section,
    paragraph,
    0,
    '',
    bytes,
    widthHwp,
    heightHwp,
    dimensions.width,
    dimensions.height,
    ext,
    spec.altText || spec.caption || '',
  );
  if (!result?.ok) throw new Error('그림을 넣지 못했습니다.');
  wasm.setPictureProperties(section, result.paraIdx, result.controlIdx, { treatAsChar: true });
  return {
    sectionIndex: section,
    paragraphIndex: result.paraIdx + 1,
    charOffset: 0,
  };
}

function documentPositionCellPath(position: DocumentPosition): CellPathEntry[] {
  if (Array.isArray(position?.cellPath) && position.cellPath.length > 0) {
    return position.cellPath.map((entry) => ({
      controlIndex: Number(entry.controlIndex ?? 0),
      cellIndex: Number(entry.cellIndex ?? 0),
      cellParaIndex: Number(entry.cellParaIndex ?? 0),
    }));
  }
  if (
    position?.parentParaIndex !== undefined &&
    position?.controlIndex !== undefined &&
    position?.cellIndex !== undefined
  ) {
    return [{
      controlIndex: Number(position.controlIndex),
      cellIndex: Number(position.cellIndex),
      cellParaIndex: Number(position.cellParaIndex ?? 0),
    }];
  }
  return [];
}

function resolvePictureWidthHwp(
  width: EmbedPictureSpec['width'],
  naturalWidthPx: number,
): number {
  if (width && typeof width === 'object' && Number.isFinite(width.mm)) {
    return Math.max(1, Math.round(width.mm * (7200 / 25.4)));
  }
  return Math.max(1, Math.round((naturalWidthPx || 960) * 75));
}

function imageMimeToExtension(mime: string): string {
  switch (mime) {
    case 'image/jpeg':
      return 'jpg';
    case 'image/webp':
      return 'webp';
    case 'image/gif':
      return 'gif';
    case 'image/png':
    default:
      return 'png';
  }
}

function readImageDimensions(bytes: Uint8Array, mime: string): { width: number; height: number } {
  const fallback = { width: 960, height: 540 };
  if (!bytes || bytes.byteLength < 4) return fallback;
  switch (mime) {
    case 'image/png':
      return readPngDimensions(bytes) ?? fallback;
    case 'image/jpeg':
      return readJpegDimensions(bytes) ?? fallback;
    case 'image/gif':
      return readGifDimensions(bytes) ?? fallback;
    case 'image/webp':
      return readWebpDimensions(bytes) ?? fallback;
    default:
      return fallback;
  }
}

/** PNG — IHDR 청크의 width/height(32bit BE, offset 16/20). */
function readPngDimensions(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes.byteLength < 24) return null;
  const width = readUint32be(bytes, 16);
  const height = readUint32be(bytes, 20);
  return width > 0 && height > 0 ? { width, height } : null;
}

/** JPEG — SOFn(C0..CF, DHT/JPG/DAC 제외) 프레임 헤더에서 height/width(16bit BE). */
function readJpegDimensions(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes[0] !== 0xff || bytes[1] !== 0xd8) return null; // SOI
  const len = bytes.byteLength;
  let offset = 2;
  while (offset + 9 < len) {
    if (bytes[offset] !== 0xff) {
      offset += 1;
      continue;
    }
    let marker = bytes[offset + 1] ?? 0;
    while (marker === 0xff && offset + 1 < len) {
      offset += 1; // 마커 앞 fill 바이트(0xff) 스킵
      marker = bytes[offset + 1] ?? 0;
    }
    offset += 2;
    // 길이 없는 standalone 마커: TEM(01), RSTn(D0..D7), EOI(D9)
    if (marker === 0xd9 || marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) continue;
    const segLen = readUint16be(bytes, offset);
    const isSof = marker >= 0xc0 && marker <= 0xcf
      && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc;
    if (isSof) {
      // SOF 세그먼트 = len(2)+precision(1)+h(2)+w(2) 최소 7바이트. 잘린 SOF는 fallback.
      if (segLen < 7 || offset + 7 > len) return null;
      const height = readUint16be(bytes, offset + 3);
      const width = readUint16be(bytes, offset + 5);
      return width > 0 && height > 0 ? { width, height } : null;
    }
    if (segLen < 2) return null;
    offset += segLen;
  }
  return null;
}

/** GIF — 논리 화면 기술자의 width/height(16bit LE, offset 6/8). */
function readGifDimensions(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes.byteLength < 10) return null;
  // "GIF87a" 또는 "GIF89a" 정확 매칭
  if (bytes[0] !== 0x47 || bytes[1] !== 0x49 || bytes[2] !== 0x46 || bytes[3] !== 0x38) return null;
  if ((bytes[4] !== 0x37 && bytes[4] !== 0x39) || bytes[5] !== 0x61) return null;
  const width = readUint16le(bytes, 6);
  const height = readUint16le(bytes, 8);
  return width > 0 && height > 0 ? { width, height } : null;
}

/** WebP — VP8(lossy)/VP8L(lossless)/VP8X(extended) 세 컨테이너의 치수. */
function readWebpDimensions(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes.byteLength < 30) return null;
  // "RIFF" .... "WEBP"
  if (bytes[0] !== 0x52 || bytes[1] !== 0x49 || bytes[2] !== 0x46 || bytes[3] !== 0x46) return null;
  if (bytes[8] !== 0x57 || bytes[9] !== 0x45 || bytes[10] !== 0x42 || bytes[11] !== 0x50) return null;
  // RIFF 선언 크기('WEBP' 4바이트 이상)가 실제 버퍼를 넘으면 잘린 파일 → fallback.
  const riffSize = readUint32le(bytes, 4);
  if (riffSize < 4 || riffSize + 8 > bytes.byteLength) return null;
  const fourcc = String.fromCharCode(bytes[12] ?? 0, bytes[13] ?? 0, bytes[14] ?? 0, bytes[15] ?? 0);
  const chunkSize = readUint32le(bytes, 16);
  if (fourcc === 'VP8 ') {
    // 키프레임 start code(0x9D012A) + 치수(26-29)까지 최소 10바이트 chunk.
    if (chunkSize < 10) return null;
    if (bytes[23] !== 0x9d || bytes[24] !== 0x01 || bytes[25] !== 0x2a) return null;
    const width = readUint16le(bytes, 26) & 0x3fff;
    const height = readUint16le(bytes, 28) & 0x3fff;
    return width > 0 && height > 0 ? { width, height } : null;
  }
  if (fourcc === 'VP8L') {
    // 시그니처(1)+치수 비트필드(4) 최소 5바이트 chunk.
    if (chunkSize < 5) return null;
    if (bytes[20] !== 0x2f) return null; // 시그니처
    const b0 = bytes[21] ?? 0;
    const b1 = bytes[22] ?? 0;
    const b2 = bytes[23] ?? 0;
    const b3 = bytes[24] ?? 0;
    const width = 1 + (((b1 & 0x3f) << 8) | b0);
    const height = 1 + (((b3 & 0x0f) << 10) | (b2 << 2) | ((b1 & 0xc0) >> 6));
    return width > 0 && height > 0 ? { width, height } : null;
  }
  if (fourcc === 'VP8X') {
    // flags(4)+width-1(3)+height-1(3) 고정 10바이트 chunk.
    if (chunkSize < 10) return null;
    const width = 1 + readUint24le(bytes, 24);
    const height = 1 + readUint24le(bytes, 27);
    return width > 0 && height > 0 ? { width, height } : null;
  }
  return null;
}

function readUint16be(bytes: Uint8Array, offset: number): number {
  return ((bytes[offset] ?? 0) << 8) | (bytes[offset + 1] ?? 0);
}

function readUint16le(bytes: Uint8Array, offset: number): number {
  return (bytes[offset] ?? 0) | ((bytes[offset + 1] ?? 0) << 8);
}

function readUint24le(bytes: Uint8Array, offset: number): number {
  return (bytes[offset] ?? 0) | ((bytes[offset + 1] ?? 0) << 8) | ((bytes[offset + 2] ?? 0) << 16);
}

function readUint32le(bytes: Uint8Array, offset: number): number {
  return (
    ((bytes[offset] ?? 0) |
      ((bytes[offset + 1] ?? 0) << 8) |
      ((bytes[offset + 2] ?? 0) << 16)) +
    (bytes[offset + 3] ?? 0) * 0x1000000
  );
}

function readUint32be(bytes: Uint8Array, offset: number): number {
  return (
    ((bytes[offset] ?? 0) << 24) |
    ((bytes[offset + 1] ?? 0) << 16) |
    ((bytes[offset + 2] ?? 0) << 8) |
    (bytes[offset + 3] ?? 0)
  );
}