// 관계형: 셀 블록 드래그 범위·표 메뉴·행 전체 삭제 판정이 GearUp 표 조작 계약(TBL-SEL-003/004, TBL-MENU-001, TBL-CUT-001/002)과 같은지 본다.
// 포크는 이 규칙을 별도 순수 모듈로 두었다. v0.9.3 은 CursorState·InputHandler 안에 있으므로 제품 메서드를 직접 부른다.
import assert from 'node:assert/strict';
import test, { after } from 'node:test';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
const { CursorState } = await studio.load('/src/engine/cursor.ts');
const { InputHandler } = await studio.load('/src/engine/input-handler.ts');

interface Cell { row: number; col: number; rowSpan: number; colSpan: number }

/** 병합 셀을 뺀 나머지를 1×1 로 채운 표. */
function grid(rowCount: number, colCount: number, merged: Cell[] = []) {
  const covered = (row: number, col: number) => merged.some((cell) =>
    row >= cell.row && row < cell.row + cell.rowSpan && col >= cell.col && col < cell.col + cell.colSpan);
  const cells: Cell[] = [...merged];
  for (let row = 0; row < rowCount; row += 1) {
    for (let col = 0; col < colCount; col += 1) {
      if (!covered(row, col)) cells.push({ row, col, rowSpan: 1, colSpan: 1 });
    }
  }
  cells.sort((a, b) => a.row - b.row || a.col - b.col);
  return { rowCount, colCount, cellCount: cells.length, cells };
}

function selectionFrom(table: ReturnType<typeof grid>, row: number, col: number) {
  const cellIndex = table.cells.findIndex((cell) => cell.row === row && cell.col === col);
  const cursor = new CursorState({
    getCellInfo: (_sec: number, _para: number, _control: number, index: number) => table.cells[index],
    getTableDimensions: () => table,
    getTableCellBboxes: () => table.cells.map((cell, cellIdx) => ({ ...cell, cellIdx })),
  });
  Reflect.set(cursor, 'position', {
    sectionIndex: 0, paragraphIndex: 0, charOffset: 0,
    parentParaIndex: 0, controlIndex: 0, cellIndex, cellParaIndex: 0,
  });
  assert.ok(cursor.enterCellSelectionMode());
  return cursor;
}
const range = (startRow: number, startCol: number, endRow: number, endCol: number) =>
  ({ startRow, startCol, endRow, endCol });

test('drag range is recomputed from the anchor, so passed cells do not stick', () => {
  const cursor = selectionFrom(grid(6, 3), 2, 2);
  for (const [row, col, expected] of [
    [4, 2, range(2, 2, 4, 2)],
    [3, 2, range(2, 2, 3, 2)],
    [0, 2, range(0, 2, 2, 2)],
    [2, 0, range(2, 0, 2, 2)],
    [2, 2, range(2, 2, 2, 2)],
  ] as const) {
    cursor.setCellSelectionFocus(row, col);
    assert.deepEqual(cursor.getSelectedCellRange(), expected);
  }
});

test('drag range grows to the whole of a merged focus or anchor cell', () => {
  const wide = selectionFrom(grid(3, 19, [{ row: 0, col: 11, rowSpan: 2, colSpan: 8 }]), 0, 0);
  wide.setCellSelectionFocus(0, 11);
  assert.deepEqual(wide.getSelectedCellRange(), range(0, 0, 1, 18));

  const anchored = selectionFrom(grid(4, 4, [{ row: 0, col: 0, rowSpan: 2, colSpan: 2 }]), 0, 0);
  anchored.setCellSelectionFocus(0, 3);
  assert.deepEqual(anchored.getSelectedCellRange(), range(0, 0, 1, 3));
});

test('table context menu offers equal height, equal width, merge and split together', () => {
  const items = Reflect.get(InputHandler.prototype, 'getTableContextMenuItems').call({});
  const ids = items.flatMap((item: { type: string; commandId?: string }) =>
    (item.type === 'command' ? [item.commandId] : []));
  const at = ids.indexOf('table:cell-height-equal');
  assert.deepEqual(ids.slice(at, at + 4), [
    'table:cell-height-equal', 'table:cell-width-equal', 'table:cell-merge', 'table:cell-split',
  ]);
});

/** 행 전체일 때만 묻는다. 묻지 않으면 내용만 지운다. */
async function deleteBlock(table: ReturnType<typeof grid>, from: [number, number], to: [number, number]) {
  const cursor = selectionFrom(table, ...from);
  cursor.setCellSelectionFocus(...to);
  let cleared = 0;
  const run = Reflect.get(InputHandler.prototype, 'deleteSelectedCellBlock').call({
    cursor,
    wasm: { getTableDimensions: () => table, getTableCellBboxes: () => table.cells },
    clearSelectedCellBlock: () => { cleared += 1; },
    updateCellSelection() {},
    focusTextarea() {},
  });
  const asked = await Promise.resolve(run).then(() => false, () => true);
  return { asked, cleared };
}

test('deleting part of a row clears contents without asking', async () => {
  assert.deepEqual(await deleteBlock(grid(3, 3), [0, 1], [0, 2]), { asked: false, cleared: 1 });
});

test('deleting a full row asks first and touches nothing until answered', async () => {
  // 대화창을 띄울 document 가 없어 물으려는 순간 거절된다 — 묻기 전에는 지우지 않았음을 함께 본다.
  assert.deepEqual(await deleteBlock(grid(3, 3), [1, 0], [1, 2]), { asked: true, cleared: 0 });
});
