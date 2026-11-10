import { expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { HomeContent } from './Home';
import { setLanguage } from '../i18n';
import type { Workspace } from '../hooks/useWorkspace';
import { defaults } from '../model';
import type { HomeData } from '../lib/home';
const w = {
  theme: 'light',
  files: [],
  drag: false,
  pick: () => {},
  startHomeFlow: () => {},
  openEngines: () => {},
  repeatJob: () => {},
} as unknown as Workspace;
it('renders eight supported choices and explicit engine-install actions without empty history rows', () => {
  setLanguage('en');
  const data: HomeData = {
    usage: [],
    last: null,
    engines: { ffmpeg: false, pdfium: false, libreoffice: false },
  };
  const html = renderToStaticMarkup(<HomeContent w={w} data={data} />);
  expect((html.match(/data-home-flow=/g) || []).length).toBe(8);
  expect(html).toContain('PNG → JPG');
  expect(html).not.toContain('HEIC');
  expect(html).toContain('Install in Engines');
  expect(html).not.toContain('Your frequent conversions');
  expect(html).not.toContain('Last conversion');
});
it('renders frequent conversions and a failed last job with retry but no output actions', () => {
  setLanguage('en');
  const data = {
    usage: [{ source: 'png', target: 'jpeg', count: 3, last_used: Math.floor(Date.now() / 1000) }],
    engines: { ffmpeg: true, pdfium: false, libreoffice: false },
    last: {
      source: 'png',
      finished_at: Math.floor(Date.now() / 1000),
      job: {
        id: 2,
        state: 'failed',
        progress: 0,
        request: {
          inputs: ['C:/example/a.png'],
          to: 'jpeg',
          options: defaults,
          output_dir: 'C:/example/out',
          conflict: 'rename',
        },
        result: null,
        error: 'No output',
      },
    },
  } as HomeData;
  const html = renderToStaticMarkup(<HomeContent w={w} data={data} />);
  expect(html).toContain('Your frequent conversions');
  expect(html).toContain('Last conversion');
  expect(html).toContain('a.png');
  expect(html).toContain('Convert again');
  expect(html).not.toContain('Open output');
});

it('unknown source uses the input extension and common tiles have no icon-only row', () => {
  setLanguage('en');
  const data = {
    usage: [],
    engines: {},
    last: {
      source: null,
      finished_at: 1,
      job: {
        id: 1,
        progress: 0,
        state: 'failed',
        request: {
          inputs: ['C:/example/photo.HeIc'],
          to: 'jpeg',
          options: defaults,
          output_dir: 'C:/out',
          conflict: 'rename',
        },
        result: null,
        error: 'Input/output error: ' + 'x'.repeat(500),
      },
    },
  } as HomeData;
  const html = renderToStaticMarkup(<HomeContent w={w} data={data} />);
  expect(html).toContain('HEIC');
  expect(html).not.toContain('Source');
  expect(html).not.toContain('lucide-arrow-up-right');
  expect(html).not.toContain('x'.repeat(500));
  expect(html).toContain('…');
});
