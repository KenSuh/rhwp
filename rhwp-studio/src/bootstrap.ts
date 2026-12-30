// 임베드 호스트(GearUp)용 진입점 — 문서 수명주기는 호스트가 소유하고, 편집기 본체는 main.ts 를 그대로 쓴다.
import { StudioExtensionAPI } from '@/command/extension-api';
import type { EditorContext } from '@/command/types';
import type { EventBus } from '@/core/event-bus';
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import {
  InsertTextCommand,
  SplitParagraphCommand,
  SplitParagraphInCellCommand,
  type EditCommand,
} from '@/engine/command';
import {
  EmbedInsertPictureCommand,
  EmbedInsertTableCommand,
  type EmbedPictureSpec,
  type EmbedTableSpec,
} from '@/engine/embed-commands';
import type { InputHandler } from '@/engine/input-handler';
import type { ContextMenuItem } from '@/ui/context-menu';
import type { CanvasView } from '@/view/canvas-view';
import { mountStudio } from './main';

export interface BootstrapOpts {
  /**
   * 창 메시지 API(`rhwp-request`·`rhwp-connect`·`seal-place`) 등록 여부. **기본 false** —
   * 호스트가 자기 transport 를 가지므로 같은 메시지에 두 곳이 답하면 안 된다.
   */
  enablePostMessageApi?: boolean;
  /** 컨텍스트 메뉴를 띄우기 직전에 항목을 더하거나 다시 늘어놓는다. */
  extendContextMenuItems?(input: {
    x: number;
    y: number;
    items: ReadonlyArray<ContextMenuItem>;
    context: EditorContext;
  }): ReadonlyArray<ContextMenuItem>;
  embed?: {
    /** 줌 하한. 문서를 열 때 이보다 작게 보고 있었으면 100% 로 되돌린다. */
    minZoom?: number;
  };
}

export interface BootstrapHandle {
  wasm: WasmBridge;
  eventBus: EventBus;
  extensionAPI: StudioExtensionAPI;
  createInsertTextCommand(pos: DocumentPosition, text: string): EditCommand;
  createSplitParagraphCommand(pos: DocumentPosition): EditCommand;
  createInsertTableCommand(pos: DocumentPosition, spec: EmbedTableSpec): EditCommand;
  createInsertPictureCommand(pos: DocumentPosition, spec: EmbedPictureSpec): EditCommand;
  /** WASM·글꼴·편집기 준비 완료. 실패하면 거절된다. */
  ready: Promise<void>;
  getInputHandler(): InputHandler | null;
  getCanvasView(): CanvasView | null;
  loadFile(file: File): Promise<void>;
  /** 열지 못하면 이전 화면을 되살린 뒤 원래 오류로 거절된다. */
  loadBytes(data: Uint8Array, fileName: string, fileHandle?: WasmBridge['currentFileHandle']): Promise<void>;
  createNewDocument(): Promise<void>;
  destroy(): void;
}

/** `rootEl` 은 스튜디오 마크업(index.html 의 `#studio-root` 내용)을 담고 문서에 붙어 있어야 한다. */
export function bootstrap(rootEl: HTMLElement, opts: BootstrapOpts = {}): BootstrapHandle {
  const studio = mountStudio({
    hostOwnsDocument: true,
    enablePostMessageApi: opts.enablePostMessageApi === true,
    minZoom: opts.embed?.minZoom,
    extendContextMenu: opts.extendContextMenuItems?.bind(opts),
  });
  return {
    wasm: studio.wasm,
    eventBus: studio.eventBus,
    extensionAPI: new StudioExtensionAPI(studio.automation, studio.dispatcher),
    createInsertTextCommand: (pos, text) => new InsertTextCommand(pos, text),
    createSplitParagraphCommand: (pos) => (pos.parentParaIndex === undefined
      ? new SplitParagraphCommand(pos)
      : new SplitParagraphInCellCommand(pos)),
    createInsertTableCommand: (pos, spec) => new EmbedInsertTableCommand(pos, spec),
    createInsertPictureCommand: (pos, spec) => new EmbedInsertPictureCommand(pos, spec),
    ready: studio.ready,
    getInputHandler: studio.getInputHandler,
    getCanvasView: studio.getCanvasView,
    async loadFile(file) {
      await studio.loadFile(file, { skipUnsavedGuard: true });
    },
    async loadBytes(data, fileName, fileHandle = null) {
      try {
        await studio.loadBytes(data, fileName, fileHandle, undefined, { suppressDialogs: true, skipRecent: true });
      } catch (error) {
        studio.restoreViewAfterFailedOpen();
        throw error;
      }
    },
    createNewDocument: studio.createNewDocument,
    destroy() {
      studio.dispose();
      rootEl.innerHTML = '';
    },
  };
}
