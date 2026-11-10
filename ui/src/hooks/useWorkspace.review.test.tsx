// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import { defaults, type FileRow } from '../model';
const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  drops: [] as ((e: any) => void)[],
  queue: { data: { rows: [] as any[], counts: {}, total: 0, offset: 0 }, refresh: vi.fn() },
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: mocks.invoke,
  isTauri: () => false,
  Channel: class {
    onmessage: any;
  },
}));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({
    label: 'main',
    onDragDropEvent: (f: any) => {
      mocks.drops.push(f);
      return Promise.resolve(() => {});
    },
  }),
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('./useQueue', () => ({ useQueue: () => mocks.queue }));
import { useWorkspace, type Workspace } from './useWorkspace';
let w: Workspace;
let host: HTMLDivElement;
let root: ReturnType<typeof createRoot>;
const good = {
  path: 'C:/batch/a/b/x.png',
  info: { format: 'png' },
  error: null,
  targets: ['webp', 'pdf', 'flac'],
} as FileRow;
const prefs = {
  language: 'en',
  theme: 'light',
  accent: '#6750A4',
  jobs: 1,
  codec: defaults,
  output_dir: null,
  conflict: 'rename',
  keep_structure: true,
  retention: { days: 90, max_terminal: 20000 },
};
beforeEach(async () => {
  (globalThis as any).IS_REACT_ACT_ENVIRONMENT = true;
  mocks.invoke.mockReset();
  mocks.queue.data.rows = [];
  mocks.drops = [];
  mocks.invoke.mockImplementation(async (command: string, args: any) => {
    if (command === 'preferences_get') return prefs;
    if (command === 'capabilities') return { max_workers: 4, presets: [] };
    if (command === 'inspect_files') args.onBatch.onmessage([good]);
    if (command === 'enqueue') return [91];
    return false;
  });
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
  function Probe() {
    w = useWorkspace();
    return null;
  }
  await act(async () => root.render(<Probe />));
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});
it('ignores old jobs when a file is newly selected', async () => {
  mocks.queue.data.rows = [{ id: 4, first_input: good.path, to: 'jpeg', state: 'done' }];
  await act(async () => w.addPaths([good.path]));
  expect(w.statusByPath.size).toBe(0);
});
it('resets page selection with a changed file set', async () => {
  await act(async () =>
    w.setOptions({ ...defaults, pdf: { action: 'select', pages: [2], degrees: 90 } }),
  );
  await act(async () => w.addPaths([good.path]));
  expect(w.options.pdf?.pages ?? []).toEqual([]);
});
it('does not send invalid hidden PDF pages and skips unsupported rows', async () => {
  await act(async () => {
    w.setFiles([good, { path: 'bad.bin', info: null, error: 'Unsupported', targets: [] }]);
    w.setTarget('webp');
    w.setOptions({ ...defaults, pdf: { action: 'select', pages: [0], degrees: 90 } });
  });
  await act(async () => w.submit());
  const request = mocks.invoke.mock.calls.find((c) => c[0] === 'enqueue')?.[1].requests;
  expect(request?.length).toBe(1);
  expect(request?.[0].options.pdf.pages).toEqual([]);
});
it('keeps lossless guarantees on media targets', async () => {
  await act(async () => {
    w.setFiles([good]);
    w.setTarget('flac');
    w.setOptions({ ...defaults, lossless: true });
  });
  expect(w.options.lossless).toBe(true);
});
it('tracks all concurrent inspections until completion and cancels all', async () => {
  const resolves: Array<() => void> = [];
  mocks.invoke.mockImplementation((cmd: string) =>
    cmd === 'inspect_files' ? new Promise<void>((r) => resolves.push(r)) : Promise.resolve(false),
  );
  let a: Promise<unknown>, b: Promise<unknown>;
  await act(async () => {
    a = w.addPaths(['one']);
    b = w.addPaths(['two']);
  });
  await act(async () => w.cancelInspect());
  const calls = mocks.invoke.mock.calls.filter((c) => c[0] === 'cancel_operation');
  expect(new Set(calls.map((c) => c[1].id)).size).toBe(2);
  await act(async () => resolves[0]());
  await a!;
  expect(w.busy).toBe(true);
  await act(async () => resolves[1]());
  await b!;
  expect(w.busy).toBe(false);
});
it('dragged folders use the batch root as automatic output base', async () => {
  await act(async () => {
    mocks.drops[0]({ payload: { type: 'drop', paths: ['C:/batch'] } });
  });
  await act(async () => {
    w.setTarget('webp');
  });
  await act(async () => w.submit());
  const requests = mocks.invoke.mock.calls.find((c) => c[0] === 'enqueue')?.[1].requests;
  expect(requests?.[0].output_dir.replaceAll('\\', '/')).toBe('C:/batch/Convertine Output/a/b');
  await act(async () => w.setFiles([]));
  await act(async () => w.addPaths([good.path]));
  await act(async () => w.submit());
  const last = mocks.invoke.mock.calls.filter((c) => c[0] === 'enqueue').at(-1)?.[1].requests;
  expect(last?.[0].output_dir.replaceAll('\\', '/')).toBe('C:/batch/a/b/Convertine Output');
});
