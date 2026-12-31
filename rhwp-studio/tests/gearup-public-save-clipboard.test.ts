// 관계형: Studio 가 부르는 공개 경로(WasmBridge)로 저장 거부·복사·오려 붙이기 뒤의 저장본을 본다.
import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import type { WasmBridge } from '../src/core/wasm-bridge.ts';
import {
  CROSS_PARAGRAPH_FIELD, FIELD_BEGIN as begin, FIELD_END as end, PNG, cell, fieldSequence, hwpxOf, para, sectionXml,
} from './support/gearup-hwpx.ts';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
await studio.initWasm();
const { WasmBridge: Bridge } = await studio.load('/src/core/wasm-bridge.ts');
const { CursorState } = await studio.load('/src/engine/cursor.ts');
const { InputHandler } = await studio.load('/src/engine/input-handler.ts');
const { CommandHistory } = await studio.load('/src/engine/history.ts');
const { handleSelectAll, onCopy, onCut, onPaste } = await studio.load('/src/engine/input-handler-keyboard.ts');

function open(content: string, images: readonly string[] = []): WasmBridge {
  const wasm = new Bridge();
  wasm.loadDocument(hwpxOf(content, images), 'public.hwpx');
  return wasm;
}

/** 저장본을 다시 열어 저장한 XML. */
function reopened(wasm: WasmBridge): string {
  const again = new Bridge();
  again.loadDocument(wasm.exportHwpx(), 'again.hwpx');
  return sectionXml(again.exportHwpx());
}

const text = (value: string) => `<hp:t>${value}</hp:t>`;
const picture = (reference: string) => para(
  '<hp:pic id="1" zOrder="0" numberingType="PICTURE" textWrap="TOP_AND_BOTTOM" textFlow="BOTH_SIDES" lock="0">'
  + '<hp:sz width="100" widthRelTo="ABSOLUTE" height="100" heightRelTo="ABSOLUTE" protect="0"/>'
  + '<hp:pos treatAsChar="1" vertRelTo="PARA" horzRelTo="PARA" vertAlign="TOP" horzAlign="LEFT" vertOffset="0" horzOffset="0"/>'
  + `<hc:img xmlns:hc="http://www.hancom.co.kr/hwpml/2011/core" binaryItemIDRef="${reference}"/></hp:pic>`,
);
const nested = (depth: number, inner: string): string => depth === 0 ? inner : cell(nested(depth - 1, inner));

for (const depth of [0, 1, 2]) {
  test(`exportHwpx() refuses a lost picture at table depth ${depth} and keeps valid siblings`, () => {
    const body = (reference: string) =>
      para(text('BEFORE')) + nested(depth, para(text('SIBLING')) + picture(reference)) + para(text('AFTER'));
    for (const reference of ['image7', 'image0', 'foo']) {
      assert.throws(() => open(body(reference)).exportHwpx(), /binaryItemIDRef/, reference);
    }
    const xml = reopened(open(body('')));
    for (const kept of ['BEFORE', 'SIBLING', 'AFTER', 'binaryItemIDRef=""']) assert.equal(xml.split(kept).length, 2, kept);
    assert.equal(xml.split('<hp:tbl ').length - 1, depth);
  });
}

// 열 때 풀리지 않은 참조는 뒤에 넣는 그림의 번호가 되어서는 안 된다. 그 그림을 지정하거나 지워야 저장된다.
for (const [name, dangling, images] of [
  ['the missing first slot', 'image1', []],
  ['the next free slot', 'image2', ['image1']],
  ['the next free slot behind a renamed item', 'image2', ['logo']],
  ['a noncanonical name', 'foo1', []],
] as const) {
  for (const depth of [0, 1]) {
    test(`inserting a picture never resolves a dangling reference to ${name} at depth ${depth}`, () => {
      const wasm = open(
        nested(depth, picture(dangling)) + images.map((id) => picture(id)).join('') + para(text('OTHER')), images,
      );
      const other = 1 + images.length;
      assert.throws(() => wasm.exportHwpx(), /binaryItemIDRef/, 'before');
      assert.equal(wasm.insertPicture(0, other, 0, '', PNG, 100, 100, 1, 1, 'png').ok, true);
      assert.throws(() => wasm.exportHwpx(), new RegExp(`binaryItemIDRef.*${dangling}`), 'after an unrelated insert');
      const path = depth === 0 ? '' : JSON.stringify([{ controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }]);
      wasm.assignPictureImage(0, 0, path, 0, PNG, 1, 1, 'png');
      const references = [...reopened(wasm).matchAll(/binaryItemIDRef="([^"]*)"/g)].map((found) => found[1]);
      assert.equal(references.length, 2 + images.length);
      assert.ok(references.every((reference) => /^image[1-9]\d*$/.test(reference)), references.join());
      assert.notEqual(references[0], references.at(-1), 'the assigned and the inserted picture stay apart');
    });
  }
}

const count = (xml: string, needle: string): number => xml.split(needle).length - 1;
const secret = cell(para(begin + text('SECRET') + end));
for (const start of [0, 1]) {
  for (const cut of [false, true]) {
    test(`${cut ? 'cutting' : 'copying'} [${start}, 2) before a merged trailing table leaves one table`, () => {
      for (const atCaret of [false, true]) {
        const wasm = open(para(text('ZZ')) + secret + para(text('DEST')));
        wasm.mergeParagraph(0, 1);
        wasm.copySelection(0, 0, start, 0, 2, atCaret);
        if (cut) wasm.deleteRange(0, 0, start, 0, 2, atCaret);
        wasm.pasteInternal(0, 1, 0, atCaret);
        const xml = reopened(wasm);
        assert.deepEqual(
          [count(xml, '<hp:tbl '), count(xml, 'SECRET'), count(xml, '<hp:fieldBegin '), count(xml, '<hp:fieldEnd ')],
          [1, 1, 1, 1],
        );
        assert.equal(count(xml, `${'ZZ'.slice(start)}DEST`), 1);
      }
    });
  }
}

const field = (id: number, inner: string) =>
  `${begin.replace('id="1"', `id="${id}"`)}${inner}${end.replace('beginIDRef="1"', `beginIDRef="${id}"`)}`;
for (const [name, source, begins] of [
  ['last', field(1, text('A')) + field(2, ''), 4],
  ['interior', field(1, text('A')) + field(2, '') + field(3, text('B')), 5],
] as const) {
  test(`an empty field at the ${name} selection edge is copied whole`, () => {
    const wasm = open(para(source) + para(text('T')));
    wasm.copySelection(0, 0, 0, 0, 1, true);
    wasm.pasteInternal(0, 1, 0, true);
    const xml = reopened(wasm);
    assert.deepEqual([count(xml, '<hp:fieldBegin '), count(xml, '<hp:fieldEnd ')], [begins, begins]);
  });
}

for (const depth of [0, 1, 2]) {
  test(`cut and paste inside one field keeps its contents at cell depth ${depth}`, () => {
    for (const atCaret of [false, true]) {
      const wasm = open(nested(depth, CROSS_PARAGRAPH_FIELD));
      const path = (cellParaIndex: number) => JSON.stringify(Array.from({ length: depth }, (_, step) => (
        { controlIndex: 0, cellIndex: 0, cellParaIndex: step === depth - 1 ? cellParaIndex : 0 })));
      if (depth === 0) {
        wasm.copySelection(0, 1, 0, 1, 1, atCaret);
        wasm.deleteRange(0, 1, 0, 1, 1, atCaret);
        wasm.pasteInternal(0, 1, 1, atCaret);
      } else {
        wasm.copySelectionInCellByPath(0, 0, path(1), 1, 0, 1, 1, atCaret);
        wasm.deleteRangeInCellByPath(0, 0, path(1), 1, 0, 1, 1, atCaret);
        wasm.pasteInternalInCellByPath(0, 0, path(1), 1, atCaret);
      }
      const marks = fieldSequence(wasm.exportHwpx()).filter((token) => !/^\/?p$/.test(token))
        .map((token) => token.startsWith('fieldBegin') ? '[' : token.startsWith('fieldEnd') ? ']' : token.slice(1, -1));
      assert.equal(marks.join(''), 'ZZ[12BA]CD');
      assert.equal(count(reopened(wasm), '<hp:fieldEnd '), 1);
    }
  });
}

const marks = (hwpx: Uint8Array): string => fieldSequence(hwpx).filter((token) => !/^\/?p$/.test(token))
  .map((token) => token.startsWith('fieldBegin') ? '[' : token.startsWith('fieldEnd') ? ']' : token.slice(1, -1))
  .join('');
/** `Z[ABC][DEF]Y` 처럼 적은 한 문단. */
const marked = (source: string): string => {
  let id = 0;
  return para([...source].map((ch) => {
    if (ch === '[') return begin.replace('id="1"', `id="${id += 1}"`);
    return ch === ']' ? end.replace('beginIDRef="1"', `beginIDRef="${id}"`) : text(ch);
  }).join(''));
};
for (const depth of [0, 1, 2]) {
  for (const [name, from, cut, to, expected] of [
    ['copying the start of one field', 1, false, 5, 'Z[ABC][DAEF]Y'],
    ['cutting the start of one field', 1, true, 4, 'Z[BC][DAEF]Y'],
    ['copying the middle of one field', 2, false, 5, 'Z[ABC][DBEF]Y'],
    ['copying the end of one field', 3, false, 5, 'Z[ABC][DCEF]Y'],
    ['cutting the end of one field', 3, true, 4, 'Z[AB][DCEF]Y'],
    ['copying back into the same field', 1, false, 2, 'Z[AABC][DEF]Y'],
    ['copying onto the end of the same field', 1, false, 4, 'Z[ABCA][DEF]Y'],
  ] as const) {
    test(`${name} into a field joins the destination at cell depth ${depth} (offset ${to})`, () => {
      for (const atCaret of [false, true]) {
        const wasm = open(nested(depth, marked('Z[ABC][DEF]Y')));
        assert.equal(marks(wasm.exportHwpx()), 'Z[ABC][DEF]Y');
        if (depth === 0) {
          wasm.copySelection(0, 0, from, 0, from + 1, atCaret);
          if (cut) wasm.deleteRange(0, 0, from, 0, from + 1, atCaret);
          wasm.pasteInternal(0, 0, to, atCaret);
        } else {
          const path = JSON.stringify(Array.from({ length: depth }, () => (
            { controlIndex: 0, cellIndex: 0, cellParaIndex: 0 })));
          wasm.copySelectionInCellByPath(0, 0, path, 0, from, 0, from + 1, atCaret);
          if (cut) wasm.deleteRangeInCellByPath(0, 0, path, 0, from, 0, from + 1, atCaret);
          wasm.pasteInternalInCellByPath(0, 0, path, to, atCaret);
        }
        const saved = wasm.exportHwpx();
        const again = new Bridge();
        again.loadDocument(saved, 'again.hwpx');
        for (const hwpx of [saved, again.exportHwpx()]) assert.equal(marks(hwpx), expected, `atCaret=${atCaret}`);
      }
    });
  }
}

/** 제품의 커서·선택 삭제·되돌리기와 키보드 처리기를 DOM 없이 잇는다. */
function editor(content: string, at: object = {}) {
  const wasm = open(content);
  const cursor = new CursorState(wasm);
  const history = new CommandHistory();
  const host = {
    active: true, editMode: 'edit', wasm, cursor, history,
    updateCaret() {}, getNonEmptyHeaderFooterSelection: () => null, isFormMode: () => false,
    canDeleteSelectionInFormMode: () => InputHandler.prototype.canDeleteSelectionInFormMode.call(host),
    onCopy: (event: unknown) => onCopy.call(host, event),
    deleteSelection: (options?: object) => InputHandler.prototype.deleteSelection.call(host, options),
    executeOperation(operation: any) {
      cursor.moveTo(operation.kind === 'command' ? history.execute(operation.command, wasm) : operation.operation(wasm));
    },
  };
  const event = (data: Map<string, string>) => ({
    preventDefault() {},
    clipboardData: {
      setData: (type: string, value: string) => { data.set(type, value); },
      getData: (type: string) => data.get(type) ?? '',
    },
  });
  cursor.moveTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, ...at });
  return {
    cursor,
    wasm,
    selectAll: () => handleSelectAll.call(host),
    select(from: number, to: number) {
      cursor.clearSelection();
      cursor.moveTo({ ...cursor.getPosition(), charOffset: from });
      cursor.setAnchor();
      cursor.moveTo({ ...cursor.getPosition(), charOffset: to });
    },
    copy() { const data = new Map<string, string>(); onCopy.call(host, event(data)); return data; },
    cut() { const data = new Map<string, string>(); onCut.call(host, event(data)); return data; },
    paste(data: Map<string, string>) { onPaste.call(host, event(data)); },
    undo() {
      cursor.moveTo(history.undo(wasm));
      InputHandler.prototype.restoreSelectionAfterUndo.call(host, history.peekRedoTop());
    },
    redo() { cursor.moveTo(history.redo(wasm)); },
    xml: () => reopened(wasm),
  };
}

const floating = secret.replace('<hp:tbl ', '<hp:t>ZZ</hp:t><hp:tbl ');
const inline = floating.replace('<hp:tr>', '<hp:pos treatAsChar="1" vertRelTo="PARA" horzRelTo="PARA"/><hp:tr>');
const twice = floating.replace('</hp:tbl>', `</hp:tbl>${/<hp:tbl .*<\/hp:tbl>/.exec(secret)![0]}`);
const trailing = [
  ['a floating table', floating, 1],
  ['an inline table', inline, 1],
  ['two floating tables', twice, 2],
  ['a table without text', secret, 1],
  ['a field and a floating table', floating.replace('<hp:t>ZZ</hp:t>', `${field(9, text('F'))}<hp:t>ZZ</hp:t>`), 1],
] as const;
const inCell = {
  parentParaIndex: 0, controlIndex: 0, cellIndex: 0, cellParaIndex: 0,
  cellPath: [{ controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }],
};
for (const [place, at, wrap, outer] of [
  ['document', {}, (inner: string) => inner, 0],
  ['cell', inCell, (inner: string) => cell(inner), 1],
] as const) {
  for (const [object, last, tables] of trailing) {
    for (const [lines, content] of [
      ['one paragraph', last], ['two paragraphs', para(text('HEAD')) + last], ['the table first', last + para(text('TAIL'))],
    ] as const) {
      test(`Select All in a ${place} takes ${object} after the text (${lines})`, () => {
        const secrets = (html: string) => count(html, 'SECRET');
        const copied = editor(wrap(content), at);
        copied.selectAll();
        copied.cursor.moveTo(copied.cursor.getPosition()); // 뒤늦게 끝난 쪽 나누기가 캐럿 좌표를 다시 구한다.
        const data = copied.copy();
        assert.equal(secrets(data.get('text/html') ?? ''), tables, 'system HTML');
        assert.equal(data.get('text/plain')?.includes('ZZ'), last.includes('ZZ'));
        copied.cursor.clearSelection();
        copied.paste(data);
        assert.equal(count(copied.xml(), 'SECRET'), 2 * tables, 'internal paste');

        const cut = editor(wrap(content), at);
        const before = cut.xml();
        cut.selectAll();
        const moved = cut.cut();
        assert.equal(secrets(moved.get('text/html') ?? ''), tables, 'cut HTML');
        const cleared = cut.xml();
        assert.deepEqual([count(cleared, '<hp:tbl '), count(cleared, 'ZZ'), count(cleared, 'HEAD'), count(cleared, 'TAIL')], [outer, 0, 0, 0]);
        cut.undo();
        assert.equal(cut.xml(), before, 'undo');
        if (place === 'document') assert.equal(secrets(cut.copy().get('text/html') ?? ''), tables, 'undo selection');
        cut.redo();
        assert.equal(cut.xml(), cleared, 'redo');
        cut.paste(moved);
        const back = cut.xml();
        for (const word of ['SECRET', 'ZZ', 'HEAD', 'TAIL']) {
          assert.equal(count(back, word), count(before, word), `${word} after cut and paste`);
        }
      });
    }
  }

  test(`an ordinary [0, 2) selection in a ${place} keeps excluding the table after the caret leaves a Select All`, () => {
    const moved = editor(wrap(floating), at);
    moved.selectAll();
    const end = moved.cursor.getPosition();
    moved.cursor.moveTo({ ...end, charOffset: 1 });
    moved.cursor.moveTo(end);
    assert.equal(count(moved.copy().get('text/html') ?? '', 'SECRET'), 0);
  });

  test(`an ordinary [0, 2) selection in a ${place} leaves the table after it`, () => {
    for (const viaSelectAll of [false, true]) {
      const copied = editor(wrap(floating), at);
      if (viaSelectAll) copied.selectAll();
      copied.select(0, 2);
      const data = copied.copy();
      assert.equal(count(data.get('text/html') ?? '', 'SECRET'), 0, 'system HTML');
      copied.cursor.clearSelection();
      copied.paste(data);
      assert.deepEqual([count(copied.xml(), 'SECRET'), count(copied.xml(), 'ZZZZ')], [1, 1]);

      const cut = editor(wrap(floating), at);
      if (viaSelectAll) cut.selectAll();
      cut.select(0, 2);
      cut.cut();
      assert.deepEqual([count(cut.xml(), '<hp:tbl '), count(cut.xml(), 'SECRET'), count(cut.xml(), 'ZZ')], [outer + 1, 1, 0]);
    }
  });
}

/** 문단은 `/`, 필드 표지는 `[`·`]` 로 적은 저장본. 끝 표지는 저마다 열린 필드 하나를 닫아야 한다. */
function pairedMarks(xml: string): string {
  const open: string[] = [];
  let sequence = '';
  for (const [token, id, reference, value] of xml.matchAll(
    /<hp:fieldBegin [^>]*?\bid="(\d+)"[^>]*>|<hp:fieldEnd [^>]*?\bbeginIDRef="(\d+)"[^>]*>|<\/hp:p>|<hp:t>([^<]*)/g,
  )) {
    if (id) { open.push(id); sequence += '['; }
    else if (reference) {
      const at = open.lastIndexOf(reference);
      assert.notEqual(at, -1, `fieldEnd without its fieldBegin ${reference}: ${sequence}`);
      open.splice(at, 1);
      sequence += ']';
    } else sequence += token === '</hp:p>' ? '/' : value;
  }
  assert.deepEqual(open, [], `fieldBegin without its fieldEnd: ${sequence}`);
  return sequence;
}

const secretTable = /<hp:tbl .*<\/hp:tbl>/.exec(cell(para(text('SECRET'))))![0];
const lines = (...source: string[]): string => source.map((line) => para(line)).join('');
for (const [place, at, wrap, emptied] of [
  ['document', {}, (inner: string) => inner, '/'],
  ['cell', inCell, (inner: string) => cell(inner), '//'],
] as const) {
  for (const [name, content] of [
    ['Z[ABC/DEF]Y/ZZ{T}', lines(text('Z') + begin + text('ABC'), text('DEF') + end + text('Y'), text('ZZ') + secretTable)],
    ['HEAD/Z[ABC/DEF]ZZ{T}', lines(text('HEAD'), text('Z') + begin + text('ABC'), text('DEF') + end + text('ZZ') + secretTable)],
    ['Z[ABC/MID/DEF]ZZ{T}', lines(text('Z') + begin + text('ABC'), text('MID'), text('DEF') + end + text('ZZ') + secretTable)],
    ['[F]ZZ{T}', lines(field(1, text('F')) + text('ZZ') + secretTable)],
    ['[]ZZ{T}', lines(field(1, '') + text('ZZ') + secretTable)],
    ['[A[B/C]D]{T}/[]', lines(
      begin + text('A') + begin.replace('id="1"', 'id="2"') + text('B'),
      text('C') + end.replace('"1"', '"2"') + text('D') + end + secretTable, field(3, ''))],
  ] as const) {
    test(`Select All and cut in a ${place} takes both markers of every field in ${name}`, () => {
      const cut = editor(wrap(content), at);
      const before = cut.xml();
      const original = pairedMarks(before);
      cut.selectAll();
      const moved = cut.cut();
      const cleared = cut.xml();
      assert.equal(pairedMarks(cleared), emptied, 'cut');
      cut.undo();
      assert.equal(cut.xml(), before, 'undo');
      cut.redo();
      assert.equal(cut.xml(), cleared, 'redo');
      cut.paste(moved);
      // 본문의 개체 붙여넣기는 필드가 없어도 뒤에 빈 문단을 하나 둔다. 필드 소속은 그 앞까지로 본다.
      const written = (sequence: string) => sequence.replace(/\/+$/, '');
      assert.equal(written(pairedMarks(cut.xml())), written(original), 'paste back');
    });
  }
}
