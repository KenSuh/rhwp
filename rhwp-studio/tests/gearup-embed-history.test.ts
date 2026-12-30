// 관계형: 임베드 표·그림 커맨드가 공용 되돌리기 이력의 스냅샷 예산을 지키고 넣은 순서와 캐럿을 지키는지 본다.
// 스냅샷은 실제 WASM 저장소를 쓴다 — 신고를 빠뜨리면 코어가 아직 쓰는 스냅샷을 밀어내 «스냅샷 N 없음» 이 난다.
import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import type { DocumentPosition } from '../src/core/types.ts';
import type { EditCommand } from '../src/engine/command.ts';
import type { WasmBridge } from '../src/core/wasm-bridge.ts';
import { cell, hwpxOf, para, sectionXml } from './support/gearup-hwpx.ts';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
await studio.initWasm();
const { WasmBridge: Bridge } = await studio.load('/src/core/wasm-bridge.ts');
const { CommandHistory } = await studio.load('/src/engine/history.ts');
const command = await studio.load('/src/engine/command.ts');
const embed = await studio.load('/src/engine/embed-commands.ts');

const at = (charOffset: number): DocumentPosition => ({ sectionIndex: 0, paragraphIndex: 0, charOffset });
const png = (width: number, height = 1): Uint8Array => {
  const bytes = Uint8Array.from(Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jqK8AAAAASUVORK5CYII=', 'base64',
  ));
  new DataView(bytes.buffer).setUint32(16, width);
  new DataView(bytes.buffer).setUint32(20, height);
  return bytes;
};
const picture = (position: DocumentPosition, altText = '', bytes = png(1), width: object | string = { mm: 1 }) =>
  new embed.EmbedInsertPictureCommand(position, {
    imageRef: { kind: 'binData', bytes, mime: 'image/png' }, altText, width,
  });
const table = () => new embed.EmbedInsertTableCommand(at(0), { cells: [[{ text: 'CELL' }]] });
const text = () => new command.InsertTextCommand(at(0), 'T', 0);

/** 살아 있는 스냅샷 id 를 센다. 코어가 스스로 밀어낸 것은 여기서 알 수 없고 되돌리기가 실패로 드러낸다. */
function open(content = para('<hp:t>AB</hp:t>')) {
  const wasm: WasmBridge = new Bridge();
  wasm.loadDocument(hwpxOf(content), 'history.hwpx');
  const live = new Set<number>();
  let peak = 0;
  const save = wasm.saveSnapshot.bind(wasm);
  const discard = wasm.discardSnapshot.bind(wasm);
  wasm.saveSnapshot = () => { const id = save(); live.add(id); peak = Math.max(peak, live.size); return id; };
  wasm.discardSnapshot = (id: number) => { live.delete(id); discard(id); };
  return { wasm, live, history: new CommandHistory(), peak: () => peak };
}

const state = (wasm: WasmBridge): string => sectionXml(wasm.exportHwpx());

/**
 * 이력에 남은 만큼 되돌리고 다시 실행하며 매 단계의 문서를 처음 실행 때와 맞춘다. 되돌린 수와 멈춘 자리를 준다.
 * 예산이 차면 되돌리는 동안 가장 먼 다시 실행부터 버리므로 처음 자리까지 돌아오지 못할 수 있다.
 */
function walk(
  { wasm, history }: Pick<ReturnType<typeof open>, 'wasm' | 'history'>, states: string[], from = states.length - 1,
): { undone: number; index: number } {
  let index = from;
  while (history.canUndo()) {
    assert.ok(history.undo(wasm));
    index -= 1;
    assert.ok(state(wasm) === states[index], `되돌리기 ${index}`);
  }
  const undone = from - index;
  while (history.canRedo()) {
    assert.ok(history.redo(wasm));
    index += 1;
    assert.ok(state(wasm) === states[index], `다시 실행 ${index}`);
  }
  return { undone, index };
}

function run(session: ReturnType<typeof open>, count: number, make: (index: number) => EditCommand): string[] {
  const states = [state(session.wasm)];
  for (let i = 0; i < count; i += 1) {
    session.history.execute(make(i), session.wasm);
    states.push(state(session.wasm));
  }
  return states;
}

const mixes: Record<string, (index: number) => EditCommand> = {
  pictures: () => picture(at(0)),
  tables: () => table(),
  'pictures, tables, text and shared snapshot commands': (index) => [
    () => picture(at(0)),
    table,
    text,
    () => new command.SnapshotCommand('replace', at(0), at(0), (live: WasmBridge) => {
      live.insertText(0, 0, 0, 'S');
      return at(0);
    }),
  ][index % 4](),
};
for (const [name, make] of Object.entries(mixes)) {
  test(`${name} past the snapshot capacity never offer an evicted snapshot`, () => {
    const session = open();
    const capacity = session.wasm.snapshotCapacity()!;
    assert.equal(capacity, 100);
    const states = run(session, capacity + 10, make);
    const { undone, index } = walk(session, states);
    assert.ok(undone >= capacity / 2, `${undone}개만 되돌렸다`);
    // 다시 실행으로 돌아온 이력도 끝까지 되돌릴 수 있다.
    assert.ok(walk(session, states, index).undone > 0);
    assert.ok(session.peak() <= capacity, `스냅샷 ${session.peak()}개를 들고 있었다`);
    session.history.clear(session.wasm);
    assert.equal(session.live.size, 0, '버린 이력의 스냅샷이 남았다');
  });
}

test('branching after undo drops the redo snapshots and keeps the older history valid', () => {
  const session = open();
  const { wasm, history, live } = session;
  const states = run(session, 60, () => picture(at(0)));
  for (let i = 0; i < 40; i += 1) assert.ok(history.undo(wasm));
  assert.equal(state(wasm), states[20]);
  const branch = [...states.slice(0, 21)];
  for (let i = 0; i < 70; i += 1) {
    history.execute(i % 2 ? table() : picture(at(0)), wasm);
    branch.push(state(wasm));
  }
  assert.equal(history.canRedo(), false);
  walk(session, branch);
  assert.ok(session.peak() <= 100);
  history.clear(wasm);
  assert.equal(live.size, 0);
});

test('a failed or refused embed insert restores the document and holds no snapshot', () => {
  const { wasm, history, live } = open();
  const original = state(wasm);
  history.execute(text(), wasm);
  const typed = state(wasm);
  assert.ok(history.undo(wasm));

  // 본문 그림은 문단을 가른 뒤 넣으므로 엔진이 거절하면 가른 문단까지 되돌려야 한다.
  assert.throws(() => history.execute(picture(at(1), '', new Uint8Array()), wasm));
  assert.equal(history.lastFailureRecovery, 'restored');
  assert.equal(state(wasm), original);
  assert.equal(live.size, 0);

  // 엔진이 넣지 않고 거절한 명령은 이력에 남지 않고 다시 실행할 것도 지우지 않는다.
  const refuse = wasm.createTable;
  wasm.createTable = (() => ({ ok: false })) as unknown as typeof wasm.createTable;
  history.execute(table(), wasm);
  wasm.createTable = refuse;
  assert.equal(history.canUndo(), false);
  assert.equal(live.size, 0);
  assert.ok(history.redo(wasm));
  assert.equal(state(wasm), typed);
});

test('pictures too large for the saved size fields are refused before they wrap at the WASM boundary', () => {
  for (const [bytes, width] of [
    [png(60_000_000), 'auto'], [png(60_000_000), { mm: 10 }], [png(30_000_000), { mm: 10 }],
    [png(1, 60_000_000), { mm: 1 }], [png(1), { mm: 16_000_000 }],
  ] as const) {
    for (const nested of [false, true]) {
      const { wasm, history } = open(nested ? cell(para('')) : undefined);
      const original = state(wasm);
      const position = nested
        ? { ...at(0), parentParaIndex: 0, controlIndex: 0, cellIndex: 0, cellParaIndex: 0 } : at(0);
      assert.throws(() => history.execute(picture(position, '', bytes, width), wasm));
      assert.equal(state(wasm), original);
      assert.equal(history.canUndo(), false);
    }
  }
});

for (const depth of [1, 2]) {
  for (const [content, start, expected] of [
    ['', 0, 'p0 p1 p2'], ['<hp:t>AB</hp:t>', 1, 'A p0 p1 p2 B'], ['<hp:t>AB</hp:t>', 2, 'AB p0 p1 p2'],
  ] as const) {
    test(`consecutive cell pictures keep caret and saved order at depth ${depth}: ${expected}`, () => {
      const { wasm, history } = open(depth === 1 ? cell(para(content)) : cell(cell(para(content))));
      const path = Array.from({ length: depth }, () => ({ controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }));
      let caret: DocumentPosition = {
        ...at(start), parentParaIndex: 0, controlIndex: 0, cellIndex: 0, cellParaIndex: 0, cellPath: path,
      };
      const states = [state(wasm)];
      for (const [index, name] of ['p0', 'p1', 'p2'].entries()) {
        caret = history.execute(picture(caret, name), wasm);
        assert.equal(caret.charOffset, start + index + 1);
        states.push(state(wasm));
      }
      const order = [...state(wasm).matchAll(/<hp:shapeComment>([^<]*)|<hp:t>([^<]*)/g)]
        .map(([, name, run]) => name ?? run).filter(Boolean).join(' ');
      assert.equal(order, expected);
      walk({ wasm, history }, states);
    });
  }
}
