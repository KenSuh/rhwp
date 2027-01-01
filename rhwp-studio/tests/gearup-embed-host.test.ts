// 관계형: GearUp 임베드 표면 — 창 메시지 API 의 기본 꺼짐, 도장 배치 메서드, 호스트 확장 커맨드.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test, { after } from 'node:test';
import { openStudioModules } from './support/gearup-studio.ts';

const studio = await openStudioModules();
after(() => studio.close());
const { createSealPlaceMethod, parseSealImage } = await studio.load('/src/embed/seal-place.ts');
const { installEmbedRuntime } = await studio.load('/src/embed/runtime.ts');
const { EventBus } = await studio.load('/src/core/event-bus.ts');
const { StudioExtensionAPI } = await studio.load('/src/command/extension-api.ts');
const { selectedTextSnippet } = await studio.load('/src/engine/selected-text-snippet.ts');

const seal = { data: new Uint8Array([1, 2, 3]), ext: '.PNG', naturalWidth: 40, naturalHeight: 20 };

function sealHost() {
  const eventBus = new EventBus();
  const placements: unknown[][] = [];
  const notices: Record<string, unknown>[] = [];
  let editor: object | null = { enterImagePlacementMode: (...args: unknown[]) => { placements.push(args); } };
  const method = createSealPlaceMethod({ eventBus, getInputHandler: () => editor });
  return {
    eventBus, placements, notices, method,
    call: (id: unknown, params: unknown) => method({ id, params, notify: (m: Record<string, unknown>) => notices.push(m) }),
    closeEditor: () => { editor = null; },
  };
}

test('seal-place answers placement_started, then reports the placed position once', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const host = sealHost();
  assert.deepEqual(host.call('s1', seal), { state: 'placement_started' });
  assert.deepEqual(host.placements, [[seal.data, 'png', 40, 20, 'seal.png', 's1']]);
  assert.deepEqual(host.notices, []);
  const position = { page: 1, x: 10, y: 20 };
  host.eventBus.emit('image-placement-finished', { requestId: 's1', position });
  host.eventBus.emit('image-placement-finished', { requestId: 's1', position });
  assert.deepEqual(host.notices, [{ type: 'seal-placed', id: 's1', result: { position } }]);
});

test('seal-place ignores images the user placed without a request', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const host = sealHost();
  host.call('s1', seal);
  host.eventBus.emit('image-placement-finished', { position: {} });
  host.eventBus.emit('image-placement-finished', { requestId: 'other', position: {} });
  assert.deepEqual(host.notices, []);
});

test('seal-place forgets a request that is never placed', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const host = sealHost();
  host.call('s1', seal);
  t.mock.timers.tick(120_000);
  host.eventBus.emit('image-placement-finished', { requestId: 's1', position: {} });
  assert.deepEqual(host.notices, []);
});

test('seal-place refuses bad input before entering placement mode', () => {
  const host = sealHost();
  for (const [id, params, code] of [
    ['', seal, 'SEAL_PLACE_ID_INVALID'],
    ['s', null, 'SEAL_PLACE_PARAMS_INVALID'],
    ['s', { ...seal, data: new Uint8Array() }, 'SEAL_PLACE_BYTES_INVALID'],
    ['s', { ...seal, data: [1, 256] }, 'SEAL_PLACE_BYTES_INVALID'],
    ['s', { ...seal, data: new Uint8Array(10 * 1024 * 1024 + 1) }, 'SEAL_PLACE_BYTES_TOO_LARGE'],
    ['s', { ...seal, ext: 'svg' }, 'SEAL_PLACE_EXT_INVALID'],
    ['s', { ...seal, naturalWidth: 0 }, 'SEAL_PLACE_NATURALWIDTH_INVALID'],
    ['s', { ...seal, naturalHeight: Number.NaN }, 'SEAL_PLACE_NATURALHEIGHT_INVALID'],
  ] as const) assert.throws(() => host.call(id, params), { message: code });
  assert.deepEqual(host.placements, []);
  host.closeEditor();
  assert.throws(() => host.call('s', seal), { message: 'SEAL_PLACE_EDITOR_UNAVAILABLE' });
});

test('parseSealImage accepts the byte forms postMessage can carry', () => {
  for (const data of [[1, 2, 3], new Uint8Array([1, 2, 3]).buffer, new DataView(new Uint8Array([1, 2, 3]).buffer)]) {
    assert.deepEqual(parseSealImage({ ...seal, data }).data, seal.data);
  }
});

test('embed runtime routes a legacy method to the host and leaves the rest alone', async () => {
  let listener: (event: unknown) => void = () => {};
  const replies: unknown[] = [];
  const parent = { postMessage: (message: unknown) => { replies.push(message); } };
  const uninstall = installEmbedRuntime({
    parentWindow: parent,
    hostWindow: {
      addEventListener: (_type: string, next: typeof listener) => { listener = next; },
      removeEventListener: () => { listener = () => {}; },
    },
    handlers: {},
    legacyMethods: { 'seal-place': ({ id, notify }: { id: string; notify: (m: object) => void }) => {
      notify({ type: 'seal-placed', id });
      return { state: 'placement_started' };
    } },
  });
  const send = async (method: string) => {
    listener({ data: { type: 'rhwp-request', id: 'r', method, params: {} }, ports: [], source: parent, origin: 'https://host.test' });
    await new Promise((resolve) => setTimeout(resolve));
    return replies.splice(0);
  };
  assert.deepEqual(await send('seal-place'), [
    { type: 'seal-placed', id: 'r' },
    { type: 'rhwp-response', id: 'r', result: { state: 'placement_started' } },
  ]);
  const [inherited] = await send('toString') as { error?: string }[];
  assert.ok(inherited.error, '상속받은 이름은 메서드가 아니다');
  uninstall();
});

test('the window message API is off unless the mounting side turns it on', () => {
  const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), 'utf8');
  assert.equal(source('main.ts').match(/installEmbedRuntime\(/g)?.length, 1);
  assert.match(source('main.ts'), /= !mountOptions\.enablePostMessageApi \? undefined : installEmbedRuntime\(/);
  assert.match(source('bootstrap.ts'), /enablePostMessageApi: opts\.enablePostMessageApi === true/);
  assert.match(source('standalone.ts'), /mountStudio\(\{ enablePostMessageApi: true \}\)/);
});

test('extension API runs host commands and only warns about an unknown menu', () => {
  const calls: unknown[] = [];
  const api = new StudioExtensionAPI(
    {
      registerCommand: (def: unknown) => calls.push(['register', def]),
      unregisterCommand: (id: string) => calls.push(['unregister', id]),
      addMenuItem: () => { throw new Error('no such menu'); },
      removeMenuItem: (id: string) => calls.push(['menu-', id]),
    },
    { dispatch: (id: string, params: unknown) => { calls.push(['run', id, params]); return true; } },
  );
  const warn = console.warn;
  const warnings: unknown[] = [];
  console.warn = (...args) => { warnings.push(args); };
  try { api.addMenuItem('missing', 'ext:a'); } finally { console.warn = warn; }
  assert.equal(warnings.length, 1);
  api.registerCommand({ id: 'ext:a', label: 'A', execute() {} });
  assert.equal(api.executeCommand('ext:a', { n: 1 }), true);
  api.removeMenuItem('ext:a');
  api.removeCommand('ext:a');
  assert.deepEqual(calls.map((call) => (call as unknown[])[0]), ['register', 'run', 'menu-', 'unregister']);
});

test('selection snippet joins the chosen cells by tab and line and skips the rest', () => {
  const texts = ['가', '나', '다', '라'];
  const reader = {
    getTableCellBboxes: () => [0, 1, 2, 3].flatMap((cellIdx) => {
      const box = { cellIdx, row: cellIdx >> 1, col: cellIdx & 1, rowSpan: 1, colSpan: 1 };
      return cellIdx === 0 ? [box, box] : [box]; // 첫 셀은 두 쪽에 걸쳐 상자가 둘이다
    }),
    getCellParagraphCountByPath: () => 1,
    getCellParagraphLengthByPath: () => 1,
    getTextInCellByPath: (_s: number, _p: number, path: string) => texts[JSON.parse(path)[0].cellIndex],
  };
  const selection = {
    isInCellSelectionMode: () => true,
    getCellTableContext: () => ({ sec: 0, ppi: 0, ci: 0 }),
    getSelectedCellRange: () => ({ startRow: 0, startCol: 0, endRow: 1, endCol: 1 }),
    getExcludedCells: () => new Set(['1,0']),
  };
  assert.equal(selectedTextSnippet(reader, selection, 240), '가\t나\n라');
  assert.equal(selectedTextSnippet(reader, selection, 1), '가');
  assert.equal(selectedTextSnippet(reader, selection, 0), '');
});
