import type { CommandDispatcher } from '@/command/dispatcher';
import type { CommandRegistry } from '@/command/registry';
import { formatShortcutLabel } from '@/engine/navigation-keymap';
import { ContextMenuPreview, type ContextMenuSample, type ContextPreviewKind } from './context-menu-preview';

/** 컨텍스트 메뉴 항목 정의 */
export interface ContextMenuItem {
  type: 'command' | 'separator' | 'heading';
  commandId?: string;
  params?: Record<string, unknown>;
  label?: string;
  /** 레이블 아래 한 줄 설명 */
  description?: string;
  /** 있으면 누를 때 실행하지 않고 견본 패널을 연다. 고른 번호는 `sampleIndex` 로 넘어간다. */
  samples?: ReadonlyArray<ContextMenuSample>;
  previewTitle?: string;
  previewKind?: ContextPreviewKind;
}

/** 임베드 호스트가 메뉴를 띄우기 직전에 항목을 더하거나 다시 늘어놓는 자리. */
export type ContextMenuExtension = (
  x: number,
  y: number,
  items: ReadonlyArray<ContextMenuItem>,
) => ReadonlyArray<ContextMenuItem>;

/**
 * 우클릭 컨텍스트 메뉴
 *
 * - show()로 화면 좌표에 메뉴 표시
 * - CommandDispatcher 연동: canExecute 체크로 비활성 항목 표시
 * - ESC / 외부 클릭으로 닫기
 */
export class ContextMenu {
  private el: HTMLDivElement | null = null;
  private escHandler: ((e: KeyboardEvent) => void) | null = null;
  private outsideHandler: ((e: MouseEvent) => void) | null = null;
  private readonly preview = new ContextMenuPreview();

  constructor(
    private dispatcher: CommandDispatcher,
    private registry: CommandRegistry,
    private extend?: ContextMenuExtension,
  ) {}

  /** clientX/Y에 메뉴를 표시한다 */
  show(x: number, y: number, baseItems: ContextMenuItem[]): void {
    this.hide();
    const items = this.extend?.(x, y, baseItems) ?? baseItems;

    const menu = document.createElement('div');
    menu.className = 'context-menu';

    for (const item of items) {
      if (item.type === 'separator') {
        const sep = document.createElement('div');
        sep.className = 'md-sep';
        menu.appendChild(sep);
        continue;
      }

      if (item.type === 'heading') {
        const heading = document.createElement('div');
        heading.className = 'md-heading';
        appendLabel(heading, item.label ?? '', item.description);
        menu.appendChild(heading);
        continue;
      }

      const cmdId = item.commandId!;
      const def = this.registry.get(cmdId);
      if (!def) continue;

      const row = document.createElement('div');
      row.className = 'md-item';
      row.dataset.cmd = cmdId;

      // canExecute 체크
      if (!this.dispatcher.isEnabled(cmdId)) {
        row.classList.add('disabled');
      }

      // 레이블
      if (item.description) {
        row.classList.add('has-description');
        const block = document.createElement('span');
        block.className = 'md-label-block';
        appendLabel(block, item.label ?? def.label, item.description);
        row.appendChild(block);
      } else {
        row.appendChild(document.createTextNode(item.label ?? def.label));
      }

      // 단축키 표시
      if (def.shortcutLabel) {
        const shortcut = document.createElement('span');
        shortcut.className = 'md-shortcut';
        shortcut.textContent = formatShortcutLabel(def.shortcutLabel);
        row.appendChild(shortcut);
      }

      const openPreview = item.samples?.length ? () => this.preview.show(menu, row, {
        title: item.previewTitle ?? item.label ?? def.label,
        samples: item.samples!,
        kind: item.previewKind,
        onPick: (sampleIndex) => {
          this.dispatcher.dispatch(cmdId, { ...item.params, sampleIndex });
          this.hide();
        },
      }) : null;
      if (openPreview) {
        row.classList.add('has-preview');
        if (!def.shortcutLabel) {
          const mark = document.createElement('span');
          mark.className = 'md-preview-mark';
          mark.textContent = '›';
          row.appendChild(mark);
        }
      }
      row.addEventListener('pointerenter', () => {
        if (openPreview && !row.classList.contains('disabled')) openPreview();
        else this.preview.hide();
      });
      row.addEventListener('pointerleave', () => this.preview.scheduleHide());

      // 클릭 핸들러
      row.addEventListener('click', (e) => {
        e.stopPropagation();
        if (row.classList.contains('disabled')) return;
        if (openPreview) {
          openPreview();
          return;
        }
        this.dispatcher.dispatch(cmdId, item.params);
        this.hide();
      });

      menu.appendChild(row);
    }

    document.body.appendChild(menu);
    this.el = menu;

    // 화면 경계 보정
    const rect = menu.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    if (x + rect.width > vw) x = vw - rect.width - 2;
    if (y + rect.height > vh) y = vh - rect.height - 2;
    if (x < 0) x = 0;
    if (y < 0) y = 0;
    menu.style.left = `${x}px`;
    menu.style.top = `${y}px`;

    // ESC 닫기
    this.escHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        this.hide();
      }
    };
    document.addEventListener('keydown', this.escHandler, true);

    // 외부 클릭 닫기 (다음 이벤트 루프에서 등록)
    requestAnimationFrame(() => {
      this.outsideHandler = (e: MouseEvent) => {
        const target = e.target as Node;
        if (this.el && !this.el.contains(target) && !this.preview.contains(target)) {
          this.hide();
        }
      };
      document.addEventListener('mousedown', this.outsideHandler, true);
    });
  }

  /** 메뉴를 닫는다 */
  hide(): void {
    this.preview.hide();
    if (this.escHandler) {
      document.removeEventListener('keydown', this.escHandler, true);
      this.escHandler = null;
    }
    if (this.outsideHandler) {
      document.removeEventListener('mousedown', this.outsideHandler, true);
      this.outsideHandler = null;
    }
    this.el?.remove();
    this.el = null;
  }

  /** 메뉴가 열려있는가? */
  get isOpen(): boolean {
    return this.el !== null;
  }

  dispose(): void {
    this.hide();
  }
}

/** 굵은 레이블과 그 아래 설명. 호스트가 준 글이므로 글자로만 넣는다. */
function appendLabel(parent: HTMLElement, label: string, description?: string): void {
  const name = document.createElement('strong');
  name.textContent = label;
  parent.appendChild(name);
  if (!description) return;
  const note = document.createElement('span');
  note.textContent = description;
  parent.appendChild(note);
}
