// 관계형: 호스트가 문서를 소유한 마운트는 주소창의 ?url= 을 열지 않고, 단독 실행은 계속 연다.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { openStartupDocument } from '../src/startup-document.ts';

/** 늦게 끝나는 ?url= 내려받기가 있는 시작 화면. 문서 자리는 하나다. */
function startup(hostOwnsDocument: boolean) {
  const opened: string[] = [];
  let finishDownload = () => {};
  const download = new Promise<void>((resolve) => { finishDownload = resolve; });
  const flow = openStartupDocument(hostOwnsDocument, {
    async openFromUrl() { opened.push('url:start'); await download; opened.push('url'); },
    async offerRecovery() { opened.push('recovery'); },
    async openBlank() { if (!opened.includes('url')) opened.push('blank'); },
  });
  return { opened, finishDownload, flow };
}

test('a host-owned mount never starts the ?url= download, so it cannot replace the host document', async () => {
  const { opened, finishDownload, flow } = startup(true);
  await flow;
  opened.push('host');
  finishDownload();
  await new Promise((resolve) => setTimeout(resolve));
  assert.deepEqual(opened, ['host']);
});

test('standalone start still opens ?url= first and finishes it before the later steps', async () => {
  const { opened, finishDownload, flow } = startup(false);
  await new Promise((resolve) => setTimeout(resolve));
  assert.deepEqual(opened, ['url:start']);
  finishDownload();
  await flow;
  assert.deepEqual(opened, ['url:start', 'url', 'recovery']);
});

test('?url= is read only through the guarded startup flow, and the embed bootstrap is host-owned', () => {
  const source = (path: string) => readFileSync(new URL(`../src/${path}`, import.meta.url), 'utf8');
  const main = source('main.ts');
  assert.equal(main.match(/loadFromUrlParam\(\)/g)?.length, 2, '선언 하나와 시작 흐름의 호출 하나');
  assert.match(main, /openStartupDocument\(hostOwnsDocument, \{\s*openFromUrl: async \(\) => \{ await loadFromUrlParam\(\); \}/);
  assert.match(source('bootstrap.ts'), /hostOwnsDocument: true/);
  assert.doesNotMatch(source('standalone.ts'), /hostOwnsDocument/);
});
