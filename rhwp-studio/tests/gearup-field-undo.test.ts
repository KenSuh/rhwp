// 관계형: 누름틀(fieldBegin/fieldEnd)이 편집·되돌리기·다시 실행·복사 뒤에도 저장본에서 같은 자리에 남는지 본다.
// 포크 field-undo-command.test.ts 의 사용자 관찰 계약만 옮겼다. 명령 역연산 핸들·라벨 회계처럼 포크 내부
// 구조를 보던 시험은 v0.9.3 에 그 구조가 없어 옮기지 않았다.
import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import type { DocumentPosition } from '../src/core/types.ts';
import type { EditCommand } from '../src/engine/command.ts';
import type { WasmBridge } from '../src/core/wasm-bridge.ts';
import {
  CROSS_PARAGRAPH_FIELD as body, FIELD_BEGIN as begin, FIELD_END as end, cell, fieldSequence, hwpxOf, para, sectionXml,
} from './support/gearup-hwpx.ts';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
await studio.initWasm();
const { WasmBridge: Bridge } = await studio.load('/src/core/wasm-bridge.ts');
const { CommandHistory } = await studio.load('/src/engine/history.ts');
const command = await studio.load('/src/engine/command.ts');
const embed = await studio.load('/src/engine/embed-commands.ts');

const position = (paragraphIndex: number, charOffset: number): DocumentPosition =>
  ({ sectionIndex: 0, paragraphIndex, charOffset });
const png = Uint8Array.from(Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jqK8AAAAASUVORK5CYII=', 'base64',
));

function open(content: string): { wasm: WasmBridge; history: InstanceType<typeof CommandHistory> } {
  const wasm = new Bridge();
  wasm.loadDocument(hwpxOf(content), 'field.hwpx');
  return { wasm, history: new CommandHistory() };
}

/** 저장본의 순서. 저장본을 다시 열어 저장해도 같아야 한다. */
function saved(wasm: WasmBridge): string[] {
  const bytes = wasm.exportHwpx();
  const sequence = fieldSequence(bytes);
  const reopened = new Bridge();
  reopened.loadDocument(bytes, 'reopened.hwpx');
  assert.deepEqual(fieldSequence(reopened.exportHwpx()), sequence, '재저장이 순서를 바꿨다');
  return sequence;
}

function assertExactUndoRedo(content: string, make: () => EditCommand): void {
  const { wasm, history } = open(content);
  const original = saved(wasm);
  history.execute(make(), wasm);
  const edited = saved(wasm);
  assert.notDeepEqual(edited, original, '편집이 문서를 바꾸지 않았다');
  assert.ok(history.undo(wasm));
  assert.deepEqual(saved(wasm), original, '되돌리기');
  assert.ok(history.redo(wasm));
  assert.deepEqual(saved(wasm), edited, '다시 실행');
}

const bodyEdits: Record<string, () => EditCommand> = {
  'insert at field begin': () => new command.InsertTextCommand(position(0, 2), 'XY'),
  'insert at field end': () => new command.InsertTextCommand(position(1, 2), 'XY'),
  'delete before field begin': () => new command.DeleteTextCommand(position(0, 0), 2, 'forward'),
  'delete after field end': () => new command.DeleteTextCommand(position(1, 2), 2, 'backward'),
  'line break at field end': () => new command.InsertLineBreakCommand(position(1, 2)),
  'tab at field end': () => new command.InsertTabCommand(position(1, 2)),
  'split at field begin': () => new command.SplitParagraphCommand(position(0, 2)),
  'merge backward inside field': () => new command.MergeParagraphCommand(position(1, 0)),
  'merge forward inside field': () => new command.MergeNextParagraphCommand(position(0, 4)),
  'delete selection up to field begin': () => new command.DeleteSelectionCommand(position(0, 0), position(0, 2)),
  'embed table after field': () => new embed.EmbedInsertTableCommand(position(1, 4), { cells: [[{ text: 'CELL' }]] }),
  'embed picture after field': () => new embed.EmbedInsertPictureCommand(
    position(1, 4), { imageRef: { kind: 'binData', bytes: png, mime: 'image/png' } }),
};
for (const [name, make] of Object.entries(bodyEdits)) {
  test(`cross-paragraph field survives ${name}, undo and redo`, () => assertExactUndoRedo(body, make));
}

for (const depth of [1, 2]) {
  const at = (cellParaIndex: number, charOffset: number): DocumentPosition => ({
    ...position(0, charOffset), parentParaIndex: 0, controlIndex: 0, cellIndex: 0, cellParaIndex,
    cellPath: Array.from({ length: depth }, (_, step) => ({
      controlIndex: 0, cellIndex: 0, cellParaIndex: step === depth - 1 ? cellParaIndex : 0,
    })),
  });
  const cellEdits: Record<string, () => EditCommand> = {
    insert: () => new command.InsertTextCommand(at(1, 2), 'XY'),
    delete: () => new command.DeleteTextCommand(at(1, 2), 2, 'forward'),
    split: () => new command.SplitParagraphInCellCommand(at(1, 2)),
    merge: () => new command.MergeParagraphInCellCommand(at(1, 0)),
    'merge next': () => new command.MergeNextParagraphInCellCommand(at(0, 4)),
  };
  for (const [name, make] of Object.entries(cellEdits)) {
    test(`cell depth ${depth}: ${name} has an exact field inverse`, () => {
      assertExactUndoRedo(depth === 1 ? cell(body) : cell(cell(body)), make);
    });
  }
}

// 표지를 넘는 삭제는 표지 양쪽 글을 한 번에 지운다. 어느 방향·깊이에서든 되돌리면 제자리로 돌아와야 한다.
const second = para('<hp:t>HEAD</hp:t>')
  + para(`<hp:t>A</hp:t>${begin}<hp:t>12</hp:t>${end}<hp:t>B</hp:t>`);
const crossings: [string, string, number, number, number][] = [
  ['the end marker', body, 1, 1, 2],
  ['the begin marker', body, 0, 1, 2],
  ['a whole paragraph around the end marker', body, 1, 0, 4],
  ['a whole paragraph around the begin marker', body, 0, 0, 4],
  ['both markers of a closed field', second, 1, 0, 4],
  ['one marker of a closed field', second, 1, 0, 2],
];
for (const depth of [0, 1, 2]) {
  for (const [name, content, paragraph, from, count] of crossings) {
    for (const direction of ['forward', 'backward'] as const) {
      test(`deleting ${direction} across ${name} is undone exactly at cell depth ${depth}`, () => {
        const start: DocumentPosition = depth === 0 ? position(paragraph, from) : {
          ...position(0, from), parentParaIndex: 0, controlIndex: 0, cellIndex: 0,
          cellParaIndex: depth === 1 ? paragraph : 0,
          cellPath: Array.from({ length: depth }, (_, step) => ({
            controlIndex: 0, cellIndex: 0, cellParaIndex: step === depth - 1 ? paragraph : 0,
          })),
        };
        let wrapped = content;
        for (let i = 0; i < depth; i += 1) wrapped = cell(wrapped);
        assertExactUndoRedo(wrapped, () => new command.DeleteTextCommand(start, count, direction));
      });
    }
  }
}

/** 필드가 든 두 문단에서 첫 문단 `from` 부터 둘째 문단 2 까지 복사해 뒤 문단에 붙이고, 표지 수를 센다. */
function copyIntoTarget(depth: number, from: number): { begins: number; ends: number } {
  let content = body + para('<hp:t>TARGET</hp:t>');
  for (let i = 0; i < depth; i += 1) content = cell(content);
  const { wasm } = open(content);
  if (depth === 0) {
    wasm.copySelection(0, 0, from, 1, 2);
    wasm.pasteInternal(0, 2, 0);
  } else if (depth === 1) {
    wasm.copySelectionInCell(0, 0, 0, 0, 0, from, 1, 2);
    wasm.pasteInternalInCell(0, 0, 0, 0, 2, 0);
  } else {
    const path = (cellParaIndex: number) => JSON.stringify([
      { controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }, { controlIndex: 0, cellIndex: 0, cellParaIndex },
    ]);
    wasm.copySelectionInCellByPath(0, 0, path(0), 0, from, 1, 2);
    wasm.pasteInternalInCellByPath(0, 0, path(2), 0);
  }
  const sequence = saved(wasm);
  const count = (kind: string) => sequence.filter((token) => token.startsWith(kind)).length;
  return { begins: count('fieldBegin'), ends: count('fieldEnd') };
}

for (const depth of [0, 1, 2]) {
  test(`copying a whole spanning field pastes a complete field at cell depth ${depth}`, () => {
    assert.deepEqual(copyIntoTarget(depth, 2), { begins: 2, ends: 2 });
  });
  // v0.9.3 규칙: 필드의 한쪽만 고르면 글만 붙고, 원본 필드는 그대로 하나 남는다.
  test(`copying part of a spanning field pastes no unpaired marker at cell depth ${depth}`, () => {
    assert.deepEqual(copyIntoTarget(depth, 3), { begins: 1, ends: 1 });
  });
}

test('undo chains back through typed text and a snapshot edit in order', () => {
  const { wasm, history } = open(para('<hp:t>AB</hp:t>'));
  history.execute(new command.InsertTextCommand(position(0, 0), 'X'), wasm);
  history.execute(new command.SnapshotCommand('replace', position(0, 0), position(0, 0), (live: WasmBridge) => {
    live.replaceAll('AB', 'CD', true);
    return position(0, 0);
  }), wasm);
  history.execute(new command.InsertTextCommand(position(0, 0), 'Y'), wasm);
  const text = () => wasm.getTextRange(0, 0, 0, wasm.getParagraphLength(0, 0));
  assert.equal(text(), 'YXCD');
  for (const expected of ['XCD', 'XAB', 'AB']) { assert.ok(history.undo(wasm)); assert.equal(text(), expected); }
  assert.equal(history.canUndo(), false);
  for (const expected of ['XAB', 'XCD', 'YXCD']) { assert.ok(history.redo(wasm)); assert.equal(text(), expected); }
  assert.equal(history.canRedo(), false);
});

test('a selection ending at the start of a table paragraph does not copy the table', () => {
  const table = cell(para(`${begin}<hp:t>SECRET</hp:t>${end}`)).replace('</hp:tbl>', '</hp:tbl><hp:t>ZZ</hp:t>');
  const { wasm } = open(para('<hp:t>BEFORE</hp:t>') + table + para('<hp:t>TARGET</hp:t>'));
  wasm.copySelection(0, 0, 0, 1, 0);
  wasm.pasteInternal(0, 2, 0);
  assert.equal(sectionXml(wasm.exportHwpx()).match(/<hp:tbl\b/g)?.length, 1);
  saved(wasm);
});

test('a failed embed insert leaves no half-inserted content and no undo entry', () => {
  const { wasm, history } = open(para('<hp:t>AB</hp:t>'));
  const original = saved(wasm);
  const broken = new embed.EmbedInsertPictureCommand(position(0, 1), {
    imageRef: { kind: 'binData', bytes: new Uint8Array(), mime: 'image/png' },
  });
  assert.throws(() => history.execute(broken, wasm));
  assert.deepEqual(saved(wasm), original);
  assert.equal(history.canUndo(), false);
});
