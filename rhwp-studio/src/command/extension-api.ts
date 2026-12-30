// 임베드 호스트용 확장 커맨드·메뉴 표면 — upstream `AutomationHost` 위의 얇은 어댑터다.
import type { AutomationHost } from '@/automation/host';
import type { ExtCommandDef } from '@/automation/types';
import type { CommandDispatcher } from './dispatcher';
import type { CommandDef } from './types';

export class StudioExtensionAPI {
  constructor(
    private readonly automation: AutomationHost,
    private readonly dispatcher: CommandDispatcher,
  ) {}

  /** 확장 커맨드 등록. ID 는 `ext:` 로 시작해야 하고, 아니면 던진다. */
  registerCommand(def: CommandDef): void {
    this.automation.registerCommand(def as ExtCommandDef);
  }

  removeCommand(id: string): void {
    this.automation.unregisterCommand(id);
  }

  /** 대화상자를 여는 커맨드도 실행한다 — 사용자가 화면 앞에 있는 통합이다. */
  executeCommand(commandId: string, params?: Record<string, unknown>): boolean {
    return this.dispatcher.dispatch(commandId, params);
  }

  /** 없는 메뉴·커맨드는 경고만 남긴다. 메뉴 하나가 빠졌다고 호스트 시작이 멈추면 안 된다. */
  addMenuItem(menuId: string, commandId: string, position?: 'top' | 'bottom'): void {
    try {
      this.automation.addMenuItem({ menuId, commandId, position });
    } catch (error) {
      console.warn('[ExtensionAPI]', error);
    }
  }

  removeMenuItem(commandId: string): void {
    this.automation.removeMenuItem(commandId);
  }
}
