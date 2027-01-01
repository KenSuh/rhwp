// GearUp 회귀 시험용 — Vite 로 제품 모듈을 그대로 읽고 저장소의 pkg/ WASM 을 붙인다.
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

export async function openStudioModules() {
  // 시험 파일은 프로세스마다 함께 돈다. 기본 캐시 폴더를 나눠 쓰면 서로의 폴더를 지우다 ENOTEMPTY 로 죽는다.
  const cacheDir = mkdtempSync(join(tmpdir(), 'gearup-studio-vite-'));
  const vite = await createServer({
    cacheDir,
    root: fileURLToPath(new URL('../..', import.meta.url)),
    logLevel: 'silent',
    server: { middlewareMode: true },
  });
  return {
    load: (path: string) => vite.ssrLoadModule(path),
    async initWasm(): Promise<void> {
      const { initSync } = await vite.ssrLoadModule('@wasm/rhwp.js');
      initSync({ module: readFileSync(new URL('../../../pkg/rhwp_bg.wasm', import.meta.url)) });
    },
    async close(): Promise<void> {
      await vite.close();
      rmSync(cacheDir, { recursive: true, force: true });
    },
  };
}
