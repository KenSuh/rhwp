// 현재 선택의 평문 발췌 — 임베드 호스트의 AI 메뉴가 문맥으로 읽는다. 문서와 클립보드를 바꾸지 않는다.
import type { CellBbox, CellPathEntry } from '@/core/types';
import { readSelectionText, type SelectionTextReader } from '../plugin/selection-text.ts';
import { excludedCellKey } from './cell-block-format.ts';
import type { CursorState } from './cursor';

interface TableRef { sec: number; ppi: number; ci: number; cellPath?: CellPathEntry[] }

/** 이 모듈이 문서에서 읽는 것의 전부. */
export interface SnippetReader extends SelectionTextReader {
  getTableCellBboxes(sec: number, parentPara: number, controlIdx: number): CellBbox[];
  getTableCellBboxesByPath(sec: number, parentPara: number, pathJson: string): CellBbox[];
  getCellParagraphCountByPath(sec: number, parentPara: number, pathJson: string): number;
}

export type SnippetSelection = Pick<CursorState,
  | 'isInCellSelectionMode' | 'getCellTableContext' | 'getSelectedCellRange' | 'getExcludedCells'
  | 'isInTableObjectSelection' | 'getSelectedTableRef' | 'getSelectionOrdered'>;

const collapse = (text: string): string => text.replace(/\s+/g, ' ').trim();

export function selectedTextSnippet(
  reader: SnippetReader,
  selection: SnippetSelection,
  maxChars: number,
): string {
  if (maxChars <= 0) return '';
  try {
    if (selection.isInCellSelectionMode()) {
      const table = selection.getCellTableContext();
      const range = selection.getSelectedCellRange();
      if (!table || !range) return '';
      const excluded = selection.getExcludedCells();
      return tableText(reader, table, maxChars, (cell) => {
        for (let row = cell.row; row < cell.row + Math.max(1, cell.rowSpan); row += 1) {
          for (let col = cell.col; col < cell.col + Math.max(1, cell.colSpan); col += 1) {
            if (row >= range.startRow && row <= range.endRow
              && col >= range.startCol && col <= range.endCol
              && !excluded.has(excludedCellKey(row, col))) return true;
          }
        }
        return false;
      });
    }
    if (selection.isInTableObjectSelection()) {
      const table = selection.getSelectedTableRef();
      return table ? tableText(reader, table, maxChars, () => true) : '';
    }
    const range = selection.getSelectionOrdered();
    if (!range) return '';
    // 글상자 문단도 셀과 같은 경로 API 로 읽힌다.
    const text = readSelectionText(
      reader,
      { ...range.start, isTextBox: false },
      { ...range.end, isTextBox: false },
      maxChars,
    );
    return text ? collapse(text.text) : '';
  } catch (error) {
    console.warn('[InputHandler] 선택 텍스트 추출 실패:', error);
    return '';
  }
}

/** 고른 셀을 행은 줄바꿈, 칸은 탭으로 잇는다. */
function tableText(
  reader: SnippetReader,
  table: TableRef,
  maxChars: number,
  includes: (cell: CellBbox) => boolean,
): string {
  const nested = (table.cellPath?.length ?? 0) > 1;
  const boxes = nested
    ? reader.getTableCellBboxesByPath(table.sec, table.ppi, JSON.stringify(table.cellPath))
    : reader.getTableCellBboxes(table.sec, table.ppi, table.ci);
  // 여러 쪽에 걸친 셀과 반복 제목 줄은 쪽마다 상자가 있다 — 셀마다 한 번만 읽는다.
  const cells = [...new Map(boxes.map((box) => [box.cellIdx, box])).values()]
    .filter(includes)
    .sort((a, b) => a.row - b.row || a.col - b.col);
  const outer = nested ? table.cellPath!.slice(0, -1) : [];
  const controlIndex = nested ? table.cellPath![table.cellPath!.length - 1].controlIndex : table.ci;

  const rows = new Map<number, string[]>();
  let length = 0;
  for (const cell of cells) {
    if (length >= maxChars) break;
    const pathJson = (cellParaIndex: number) =>
      JSON.stringify([...outer, { controlIndex, cellIndex: cell.cellIdx, cellParaIndex }]);
    const paragraphs: string[] = [];
    const count = reader.getCellParagraphCountByPath(table.sec, table.ppi, pathJson(0));
    for (let para = 0; para < count; para += 1) {
      const size = reader.getCellParagraphLengthByPath(table.sec, table.ppi, pathJson(para));
      paragraphs.push(reader.getTextInCellByPath(table.sec, table.ppi, pathJson(para), 0, size));
    }
    const text = collapse(paragraphs.join(' '));
    if (!text) continue;
    rows.set(cell.row, [...(rows.get(cell.row) ?? []), text]);
    length += text.length + 1;
  }
  return [...rows.values()].map((row) => row.join('\t')).join('\n').slice(0, maxChars).trim();
}
