// GearUp 회귀 시험용 — 구역 XML 한 장으로 HWPX 를 만들고, 저장본의 문단·필드·글 순서를 읽는다.
import { readFileSync } from 'node:fs';
import { crc32, inflateRawSync } from 'node:zlib';

const TEMPLATE = new URL('../../../samples/hwpx/ref/ref_empty.hwpx', import.meta.url);
const SECTION = 'Contents/section0.xml';
const MANIFEST = 'Contents/content.hpf';
/** 1×1 PNG. */
export const PNG = new Uint8Array(Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64',
));
const decoder = new TextDecoder();

function readEntries(zip: Uint8Array): Map<string, Uint8Array> {
  const view = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  let tail = zip.byteLength - 22;
  while (view.getUint32(tail, true) !== 0x06054b50) tail -= 1;
  const entries = new Map<string, Uint8Array>();
  let at = view.getUint32(tail + 16, true);
  for (let i = view.getUint16(tail + 10, true); i > 0; i -= 1) {
    const nameLength = view.getUint16(at + 28, true);
    const local = view.getUint32(at + 42, true);
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
    const packed = zip.subarray(start, start + view.getUint32(at + 20, true));
    entries.set(
      decoder.decode(zip.subarray(at + 46, at + 46 + nameLength)),
      view.getUint16(at + 10, true) === 0 ? packed : inflateRawSync(packed),
    );
    at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
  }
  return entries;
}

/** 압축하지 않은 ZIP. */
function writeEntries(entries: ReadonlyMap<string, Uint8Array>): Uint8Array {
  const chunks: Buffer[] = [];
  const directory: Buffer[] = [];
  let offset = 0;
  for (const [name, data] of entries) {
    const nameBytes = Buffer.from(name);
    const common = Buffer.alloc(26);
    common.writeUInt16LE(20, 0);
    common.writeUInt32LE(crc32(data), 10);
    common.writeUInt32LE(data.length, 14);
    common.writeUInt32LE(data.length, 18);
    common.writeUInt16LE(nameBytes.length, 22);
    const local = Buffer.concat([Buffer.from('PK\x03\x04', 'latin1'), common, nameBytes, data]);
    const trailer = Buffer.alloc(14);
    trailer.writeUInt32LE(offset, 10);
    directory.push(Buffer.concat([
      Buffer.from('PK\x01\x02\x14\x00', 'latin1'), common, trailer.subarray(0, 14), nameBytes,
    ]));
    chunks.push(local);
    offset += local.length;
  }
  const central = Buffer.concat(directory);
  const tail = Buffer.alloc(22);
  tail.write('PK\x05\x06', 0, 'latin1');
  tail.writeUInt16LE(entries.size, 8);
  tail.writeUInt16LE(entries.size, 10);
  tail.writeUInt32LE(central.length, 12);
  tail.writeUInt32LE(offset, 16);
  return new Uint8Array(Buffer.concat([...chunks, central, tail]));
}

/** 본문 XML 로 HWPX 한 부를 만든다. `images` 는 매니페스트에 올리고 데이터도 넣을 PNG 의 항목 id 다. */
export function hwpxOf(content: string, images: readonly string[] = []): Uint8Array {
  const entries = readEntries(readFileSync(TEMPLATE));
  const items = images.map((id) => {
    entries.set(`BinData/${id}.png`, PNG);
    return `<opf:item id="${id}" href="BinData/${id}.png" media-type="image/png" isEmbeded="1"/>`;
  });
  entries.set(MANIFEST, Buffer.from(
    decoder.decode(entries.get(MANIFEST)).replace('</opf:manifest>', `${items.join('')}</opf:manifest>`),
  ));
  entries.set(SECTION, Buffer.from(
    '<hs:sec xmlns:hp="http://www.hancom.co.kr/hwpml/2011/paragraph"'
    + ` xmlns:hs="http://www.hancom.co.kr/hwpml/2011/section">${content}</hs:sec>`,
  ));
  return writeEntries(entries);
}

export const sectionXml = (hwpx: Uint8Array): string => decoder.decode(readEntries(hwpx).get(SECTION));

/** 문단 여닫이·필드 시작과 끝(속성 포함)·글자를 문서 순서로 늘어놓은 것. 개체 배치와 줄 정보는 보지 않는다. */
export function fieldSequence(hwpx: Uint8Array): string[] {
  const tokens = sectionXml(hwpx)
    .matchAll(/<(?:hp:)(fieldBegin|fieldEnd)\b([^>]*?)\/?>|<(\/?)hp:p[ >]|<hp:t>([^<]*)/g);
  const sequence: string[] = [];
  for (const [, field, attributes, closing, text] of tokens) {
    if (field) sequence.push(`${field} ${attributes.trim().split(/\s+(?=\w+=)/).sort().join(' ')}`);
    else if (closing !== undefined) sequence.push(closing ? '/p' : 'p');
    else if (text) sequence.push(`"${text}"`);
  }
  return sequence;
}

export const para = (inner: string): string =>
  '<hp:p id="0" paraPrIDRef="0" styleIDRef="0" pageBreak="0" columnBreak="0" merged="0">'
  + `<hp:run charPrIDRef="0">${inner}</hp:run></hp:p>`;

export const FIELD_BEGIN =
  '<hp:ctrl><hp:fieldBegin id="1" type="CLICK_HERE" name="field" editable="1" fieldid="501"/></hp:ctrl>';
export const FIELD_END = '<hp:ctrl><hp:fieldEnd beginIDRef="1" fieldid="501"/></hp:ctrl>';

/** 누름틀이 앞 문단에서 열려 다음 문단에서 닫히는 본문. */
export const CROSS_PARAGRAPH_FIELD =
  para(`<hp:t>ZZ</hp:t>${FIELD_BEGIN}<hp:t>12</hp:t>`) + para(`<hp:t>AB</hp:t>${FIELD_END}<hp:t>CD</hp:t>`);

/** `inner` 를 담은 1×1 표 문단. */
export const cell = (inner: string): string => para(
  '<hp:tbl rowCnt="1" colCnt="1" borderFillIDRef="1"><hp:tr><hp:tc borderFillIDRef="1">'
  + `<hp:subList>${inner}</hp:subList><hp:cellAddr colAddr="0" rowAddr="0"/>`
  + '<hp:cellSpan colSpan="1" rowSpan="1"/><hp:cellSz width="1000" height="1000"/></hp:tc></hp:tr></hp:tbl>',
);
