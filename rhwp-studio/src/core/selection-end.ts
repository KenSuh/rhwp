/** 선택의 끝을 코어 범위 API 의 끝 자리로 바꾼다. */
import type { DocumentPosition } from './types';

/** 문단 뒤에 붙은 개체까지 담는 끝 자리. 코어의 `is_past_paragraph_end` 와 같은 값이다. */
export const PAST_PARAGRAPH_END = 0xffffffff;

export function selectionEndOffset(end: DocumentPosition): number {
  return end.coversTrailingObjects ? PAST_PARAGRAPH_END : end.charOffset;
}
