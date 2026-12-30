// 관계형: Studio 가 부르는 공개 경로(WasmBridge)로 저장 거부·복사·오려 붙이기 뒤의 저장본을 본다.
import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import type { WasmBridge } from '../src/core/wasm-bridge.ts';
import {
  CROSS_PARAGRAPH_FIELD, FIELD_BEGIN as begin, FIELD_END as end, cell, fieldSequence, hwpxOf, para, sectionXml,
} from './support/gearup-hwpx.ts';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
await studio.initWasm();
const { WasmBridge: Bridge } = await studio.load('/src/core/wasm-bridge.ts');

function open(content: string): WasmBridge {
  const wasm = new Bridge();
  wasm.loadDocument(hwpxOf(content), 'public.hwpx');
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
