// GearUp 회귀 시험용 — Vite 로 제품 모듈을 그대로 읽고 저장소의 pkg/ WASM 을 붙인다.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

export async function openStudioModules() {
  const vite = await createServer({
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
    close: () => vite.close(),
  };
}
