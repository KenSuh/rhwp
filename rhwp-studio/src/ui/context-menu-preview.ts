// 컨텍스트 메뉴 항목 옆에 뜨는 견본 고르기 패널 — 임베드 호스트가 항목에 `samples` 를 줄 때만 나타난다.

export type ContextPreviewVisual =
  | 'table' | 'timeline' | 'compare' | 'bar' | 'line' | 'donut'
  | 'flow' | 'org' | 'impact' | 'scene' | 'concept' | 'beforeAfter';

export type ContextPreviewKind = 'table' | 'chart' | 'diagram' | 'image';

export interface ContextMenuSample {
  title: string;
  description: string;
  visual?: ContextPreviewVisual;
}

export interface ContextMenuPreviewContent {
  title: string;
  samples: ReadonlyArray<ContextMenuSample>;
  kind?: ContextPreviewKind;
  onPick: (sampleIndex: number) => void;
}

const HIDE_DELAY_MS = 180;
const EDGE_GAP = 6;
const MAX_SAMPLES = 3;

export class ContextMenuPreview {
  private panel: HTMLDivElement | null = null;
  private sourceRow: HTMLElement | null = null;
  private hideTimer: number | null = null;

  contains(target: Node): boolean {
    return this.panel?.contains(target) ?? false;
  }

  show(menu: HTMLElement, row: HTMLElement, content: ContextMenuPreviewContent): void {
    this.cancelHide();
    if (this.panel && this.sourceRow === row) return;
    this.hide();

    const panel = document.createElement('div');
    panel.className = 'context-menu-preview';
    panel.addEventListener('pointerenter', () => this.cancelHide());
    panel.addEventListener('pointerleave', () => this.scheduleHide());

    const title = document.createElement('strong');
    title.textContent = content.title;
    const list = document.createElement('div');
    list.className = 'context-preview-list';
    content.samples.slice(0, MAX_SAMPLES).forEach((sample, index) => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'context-preview-sample';
      button.addEventListener('click', (event) => {
        event.preventDefault();
        event.stopPropagation();
        content.onPick(index);
      });
      const visual = document.createElement('span');
      visual.className = 'context-preview-visual';
      visual.innerHTML = sampleVisualSvg(sample.visual ?? content.kind ?? 'table');
      const name = document.createElement('b');
      name.textContent = sample.title;
      const description = document.createElement('span');
      description.textContent = sample.description;
      button.append(visual, name, description);
      list.appendChild(button);
    });
    panel.append(title, list);
    document.body.appendChild(panel);
    this.panel = panel;
    this.sourceRow = row;
    row.classList.add('is-preview-active');
    this.place(panel, menu, row);
  }

  scheduleHide(): void {
    this.cancelHide();
    this.hideTimer = window.setTimeout(() => this.hide(), HIDE_DELAY_MS);
  }

  hide(): void {
    this.cancelHide();
    this.sourceRow?.classList.remove('is-preview-active');
    this.sourceRow = null;
    this.panel?.remove();
    this.panel = null;
  }

  private cancelHide(): void {
    if (this.hideTimer === null) return;
    window.clearTimeout(this.hideTimer);
    this.hideTimer = null;
  }

  /** 메뉴 오른쪽에 두고, 자리가 없으면 왼쪽으로 넘긴다. */
  private place(panel: HTMLElement, menu: HTMLElement, row: HTMLElement): void {
    const menuRect = menu.getBoundingClientRect();
    const panelRect = panel.getBoundingClientRect();
    const right = menuRect.right + EDGE_GAP;
    const fitsRight = right + panelRect.width <= window.innerWidth - EDGE_GAP;
    const left = fitsRight ? right : menuRect.left - panelRect.width - EDGE_GAP;
    const top = Math.min(row.getBoundingClientRect().top, window.innerHeight - panelRect.height - EDGE_GAP);
    panel.dataset.placement = fitsRight ? 'right' : 'left';
    panel.style.left = `${Math.max(EDGE_GAP, left)}px`;
    panel.style.top = `${Math.max(EDGE_GAP, top)}px`;
  }
}

function sampleVisualSvg(shape: ContextPreviewVisual | ContextPreviewKind): string {
  switch (shape) {
    case 'bar':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><path d="M16 44H82" stroke="#cbd5e1" stroke-width="1"/><rect x="20" y="28" width="8" height="16" rx="2" fill="#16a34a"/><rect x="32" y="20" width="8" height="24" rx="2" fill="#22c55e"/><rect x="44" y="13" width="8" height="31" rx="2" fill="#15803d"/><rect x="56" y="25" width="8" height="19" rx="2" fill="#60a5fa"/><rect x="68" y="17" width="8" height="27" rx="2" fill="#f59e0b"/></svg>';
    case 'line':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><path d="M14 44H82" stroke="#cbd5e1"/><path d="M17 39L31 35L45 27L59 30L76 17" fill="none" stroke="#16a34a" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><g fill="#fff" stroke="#16a34a" stroke-width="2"><circle cx="17" cy="39" r="3"/><circle cx="31" cy="35" r="3"/><circle cx="45" cy="27" r="3"/><circle cx="59" cy="30" r="3"/><circle cx="76" cy="17" r="3"/></g></svg>';
    case 'donut':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><circle cx="33" cy="29" r="17" fill="none" stroke="#e2e8f0" stroke-width="10"/><circle cx="33" cy="29" r="17" fill="none" stroke="#16a34a" stroke-width="10" stroke-dasharray="46 107" transform="rotate(-90 33 29)"/><circle cx="33" cy="29" r="17" fill="none" stroke="#60a5fa" stroke-width="10" stroke-dasharray="30 107" stroke-dashoffset="-46" transform="rotate(-90 33 29)"/><circle cx="33" cy="29" r="7" fill="#f8fafc"/><rect x="58" y="18" width="20" height="4" rx="2" fill="#16a34a"/><rect x="58" y="28" width="16" height="4" rx="2" fill="#60a5fa"/><rect x="58" y="38" width="12" height="4" rx="2" fill="#f59e0b"/></svg>';
    case 'timeline':
    case 'flow':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><path d="M18 30H76" stroke="#86efac" stroke-width="3" stroke-linecap="round"/><g fill="#16a34a"><circle cx="18" cy="30" r="7"/><circle cx="37" cy="30" r="7"/><circle cx="56" cy="30" r="7"/><circle cx="75" cy="30" r="7"/></g><path d="M73 25L79 30L73 35" fill="none" stroke="#15803d" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    case 'org':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><rect x="33" y="8" width="28" height="12" rx="3" fill="#16a34a"/><path d="M47 20V29M22 29H72" stroke="#86efac" stroke-width="2" stroke-linecap="round"/><rect x="10" y="33" width="24" height="13" rx="3" fill="#dcfce7" stroke="#86efac"/><rect x="35" y="33" width="24" height="13" rx="3" fill="#dcfce7" stroke="#86efac"/><rect x="60" y="33" width="24" height="13" rx="3" fill="#dcfce7" stroke="#86efac"/></svg>';
    case 'impact':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><rect x="8" y="16" width="20" height="26" rx="4" fill="#fee2e2"/><rect x="37" y="12" width="20" height="34" rx="4" fill="#dbeafe"/><rect x="66" y="9" width="20" height="38" rx="4" fill="#dcfce7"/><path d="M29 29H36M58 29H65" stroke="#64748b" stroke-width="2" stroke-linecap="round"/><path d="M34 25L38 29L34 33M63 25L67 29L63 33" fill="none" stroke="#64748b" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    case 'scene':
    case 'concept':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#e0f2fe"/><rect x="8" y="34" width="78" height="14" rx="4" fill="#bbf7d0"/><rect x="17" y="23" width="30" height="18" rx="3" fill="#334155"/><rect x="52" y="18" width="22" height="23" rx="4" fill="#16a34a"/><circle cx="72" cy="14" r="7" fill="#f59e0b"/><path d="M23 28H41M57 24H69M57 30H69" stroke="#fff" stroke-width="2" stroke-linecap="round"/></svg>';
    case 'beforeAfter':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><rect x="8" y="12" width="32" height="34" rx="4" fill="#e2e8f0"/><rect x="54" y="12" width="32" height="34" rx="4" fill="#dcfce7"/><path d="M43 29H51" stroke="#16a34a" stroke-width="2" stroke-linecap="round"/><path d="M48 25L52 29L48 33" fill="none" stroke="#16a34a" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><path d="M15 35L23 27L31 34" stroke="#94a3b8" stroke-width="2" fill="none"/><path d="M61 36L68 27L78 34" stroke="#16a34a" stroke-width="2" fill="none"/></svg>';
    case 'compare':
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><rect x="9" y="10" width="34" height="38" rx="4" fill="#fff" stroke="#cbd5e1"/><rect x="51" y="10" width="34" height="38" rx="4" fill="#fff" stroke="#bbf7d0"/><rect x="14" y="18" width="20" height="4" rx="2" fill="#94a3b8"/><rect x="14" y="28" width="15" height="4" rx="2" fill="#94a3b8"/><rect x="56" y="18" width="20" height="4" rx="2" fill="#16a34a"/><rect x="56" y="28" width="15" height="4" rx="2" fill="#16a34a"/></svg>';
    case 'table':
    default:
      return '<svg viewBox="0 0 94 58" aria-hidden="true"><rect width="94" height="58" rx="6" fill="#f8fafc"/><rect x="9" y="10" width="76" height="38" rx="4" fill="#fff" stroke="#dbe3ec"/><rect x="9" y="10" width="76" height="10" rx="4" fill="#bbf7d0"/><path d="M9 29H85M9 39H85M34 10V48M60 10V48" stroke="#e2e8f0"/><rect x="15" y="26" width="13" height="3" rx="1.5" fill="#94a3b8"/><rect x="40" y="36" width="13" height="3" rx="1.5" fill="#16a34a"/><rect x="66" y="26" width="13" height="3" rx="1.5" fill="#60a5fa"/></svg>';
  }
}