// @vitest-environment jsdom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { beforeEach, afterEach, expect, it, vi } from 'vitest';
import CompressionAnalysis from '../components/CompressionAnalysis';
import Automation from './Automation';
import Presets from './Presets';
import { NumberField } from '../components/PreferenceRow';
import { defaults } from '../model';
import { setLanguage } from '../i18n';
const mocks = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: mocks.invoke }));
const profile = {
  name: 'Existing',
  filters: ['png'],
  to: 'webp',
  options: defaults,
  output_dir: 'C:/out',
  conflict: 'rename',
  naming: '{stem}',
  builtin: false,
};
const fail = vi.fn();
const w = {
  theme: 'light',
  setTheme: vi.fn(),
  fail,
  files: [],
  options: defaults,
  output: '',
  conflict: 'rename',
} as any;
let host: HTMLDivElement, root: ReturnType<typeof createRoot>;
beforeEach(() => {
  (globalThis as any).IS_REACT_ACT_ENVIRONMENT = true;
  setLanguage('en');
  fail.mockReset();
  mocks.invoke.mockReset();
  host = document.createElement('div');
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});
async function click(text: string) {
  await act(async () => {
    const b = [...host.querySelectorAll('button')].find((b) => b.textContent?.trim() === text);
    expect(b, text).toBeTruthy();
    b!.click();
  });
}
async function input(e: HTMLInputElement, value: string) {
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(e, value);
    e.dispatchEvent(new Event('input', { bubbles: true }));
  });
}
it('obsolete analysis cancellation and completion never affect the new path', async () => {
  let reject!: (e: any) => void;
  mocks.invoke.mockImplementation((cmd) =>
    cmd === 'compression_analysis' ? new Promise((_, r) => (reject = r)) : Promise.resolve(),
  );
  await act(async () => root.render(<CompressionAnalysis path="a.png" fail={fail} />));
  await click('Measure sample');
  await act(async () => root.render(<CompressionAnalysis path="b.png" fail={fail} />));
  await act(async () => reject('Cancelled'));
  expect(fail).not.toHaveBeenCalled();
  expect(host.querySelector('button')?.disabled).toBe(false);
});
it('automation edit can be cancelled before creating another rule', async () => {
  mocks.invoke.mockImplementation(async (cmd) =>
    cmd === 'profiles_list'
      ? [profile]
      : cmd === 'automations_list'
        ? [{ id: 7, name: 'Rule A', folder: 'C:/watch', profile: 'Existing', enabled: true }]
        : [],
  );
  await act(async () => root.render(<Automation w={w} />));
  await click('Edit');
  await click('Cancel');
  expect(host.querySelector<HTMLInputElement>('input[aria-label="Rule name"]')?.value).toBe('');
  expect(host.textContent).toContain('Create disabled rule');
});
it('profile trailing filter commas are normalized and accidental replacement is rejected', async () => {
  mocks.invoke.mockImplementation(async (cmd) =>
    cmd === 'profiles_list' ? [profile] : cmd === 'profile_targets' ? ['webp'] : [],
  );
  await act(async () => root.render(<Presets w={w} />));
  const inputs = [...host.querySelectorAll('section input')] as HTMLInputElement[];
  await input(inputs[0], 'Existing');
  await input(inputs[1], 'png,');
  await click('Save profile');
  expect(mocks.invoke.mock.calls.filter((c) => c[0] === 'profile_save')).toHaveLength(0);
  expect(fail).toHaveBeenCalled();
});
it('empty numeric draft cannot poison persisted conversion options', async () => {
  const change = vi.fn();
  await act(async () =>
    root.render(<NumberField value={96} min={10} max={2400} label="DPI" onChange={change} />),
  );
  const e = host.querySelector('input')!;
  await input(e, '');
  await act(async () => e.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));
  expect(change).not.toHaveBeenCalled();
});

it('normalizes trailing commas before profile save', async () => {
  mocks.invoke.mockImplementation(async (cmd) =>
    cmd === 'profiles_list' ? [profile] : cmd === 'profile_targets' ? ['webp'] : [],
  );
  await act(async () => root.render(<Presets w={w} />));
  const inputs = [...host.querySelectorAll('section input')] as HTMLInputElement[];
  await input(inputs[0], 'New');
  await input(inputs[1], 'png,');
  await click('Save profile');
  expect(mocks.invoke.mock.calls.find((c) => c[0] === 'profile_save')?.[1].profile.filters).toEqual(
    ['png'],
  );
});
it('an obsolete filter request cannot clear current profile targets', async () => {
  let reject!: (e: any) => void;
  const old = new Promise((_, r) => (reject = r));
  mocks.invoke.mockImplementation(async (cmd, args) =>
    cmd === 'profiles_list'
      ? [profile]
      : cmd === 'profile_targets'
        ? args.filters[0] === 'png'
          ? old
          : ['webp']
        : [],
  );
  await act(async () => root.render(<Presets w={w} />));
  const inputs = [...host.querySelectorAll('section input')] as HTMLInputElement[];
  await input(inputs[0], 'New');
  await input(inputs[1], 'jpeg');
  await act(async () => reject('old request failed'));
  const save = [...host.querySelectorAll('button')].find(
    (b) => b.textContent?.trim() === 'Save profile',
  )!;
  expect(save.disabled).toBe(false);
  expect(fail).not.toHaveBeenCalled();
});
it('shows a filter request failure rather than silently emptying targets', async () => {
  mocks.invoke.mockImplementation(async (cmd) => {
    if (cmd === 'profile_targets') throw new Error('unknown format');
    return cmd === 'profiles_list' ? [profile] : [];
  });
  await act(async () => root.render(<Presets w={w} />));
  expect(fail).toHaveBeenCalled();
});
it('export invalidates the prior import preview and confirmation', async () => {
  mocks.invoke.mockImplementation(async (cmd) =>
    cmd === 'profiles_list'
      ? [profile]
      : cmd === 'profile_targets'
        ? ['webp']
        : cmd === 'profile_transfer'
          ? '[]'
          : cmd === 'profile_import_preview'
            ? { entries: [{ profile, collision: false, unc: false, overwrite: false }] }
            : [],
  );
  await act(async () => root.render(<Presets w={w} />));
  await click('Export');
  await click('Import preview');
  const importing = () =>
    [...host.querySelectorAll('button')].find((b) => b.textContent?.trim() === 'Import')!;
  expect(importing().disabled).toBe(false);
  await click('Export');
  expect(importing().disabled).toBe(true);
});
