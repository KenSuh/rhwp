// 시작할 때 문서를 여는 순서 — 호스트가 문서를 소유하면 아무것도 열지 않는다.

export interface StartupDocumentSteps {
  /** `?url=` 로 받은 문서를 연다. */
  openFromUrl(): Promise<void>;
  /** 자동저장 복구를 묻는다. */
  offerRecovery(): Promise<void>;
  /** 아무도 열지 않았으면 빈 문서를 연다. */
  openBlank(): Promise<void>;
}

/**
 * `?url=` 로드와 자동저장 복구가 문서를 열 기회를 먼저 갖고, 아무도 열지 않았을 때만 빈 문서를 연다.
 *
 * 호스트가 소유한 마운트의 주소창은 호스트의 것이다. 그 `?url=` 을 읽으면 늦게 끝난 내려받기가
 * 호스트가 연 문서를 갈아치운다.
 */
export async function openStartupDocument(
  hostOwnsDocument: boolean,
  steps: StartupDocumentSteps,
): Promise<void> {
  if (hostOwnsDocument) return;
  await steps.openFromUrl();
  await steps.offerRecovery();
  await steps.openBlank();
}
