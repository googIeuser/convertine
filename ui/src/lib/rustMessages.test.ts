import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';
import table from './message-translations.json';
type Row = { file: string; line: number; text: string; error: boolean; display: boolean };
const root = fileURLToPath(new URL('../../..', import.meta.url));
const rows: Row[] = JSON.parse(
  execFileSync('python', ['-X', 'utf8', 'scripts/rust_messages.py'], {
    cwd: root,
    encoding: 'utf8',
  }),
);
// Canonical persisted identifiers and explicit Turkish desktop/tray/notification branches.
const turkishAllowlist: Record<string, string[]> = {
  'crates/core/src/profiles.rs': [
    'Fotoğraf Arşivleme',
    'Google Fotoğraflar · JPEG',
    'Google Fotoğraflar · PNG',
    'Google Fotoğraflar · WebP',
    'Kayıpsız Ses Arşivi',
    'Web Görselleri',
    'Belgeleri PDF Yap',
    'Video Uyumluluk',
  ],
  'crates/core/src/desktop.rs': ['Convertine ile dönüştür'],
  'src-tauri/src/lifecycle.rs': [
    'Aç',
    'Otomasyonları duraklat',
    'Çık',
    'Convertine · {} bekliyor · {} çalışıyor · {}%',
  ],
  'src-tauri/src/diagnostics.rs': [
    'Toplu işlem tamamlandı: {} doğrulandı, {} başarısız, {} iptal.',
  ],
};
// No broad file exemptions: each untranslatable technical payload needs a reason.
const errorAllowlist: Record<string, string> = {
  'queue worker': 'Structured tracing event name; not a returned UI error.',
  'application panic': 'Structured tracing event name; not a returned UI error.',
  'desktop startup failed': 'Structured tracing event name; not a returned UI error.',
  'quick panel': 'Structured tracing event name; not a returned UI error.',
  '': 'Empty formatting separator inside a dynamically formatted error; no user copy.',
  '\\\\?\\': 'Windows extended-length path prefix inside an error argument, never translated.',
};
it('production Rust literals use English except canonical ids and explicit Turkish branches', () => {
  expect(rows.length).toBeGreaterThan(1000);
  const violations = rows.filter(
    (r) => /[çğıİöşüÇĞÖŞÜ]/.test(r.text) && !turkishAllowlist[r.file]?.includes(r.text),
  );
  expect(violations).toEqual([]);
  // These legacy Turkish strings use ASCII only and escaped the previous character-only audit.
  expect(
    rows.filter(
      (r) =>
        /\b(?:animasyonlu|boyutu|gerektirir|gerekli|belgeleri|yap|uyumluluk|eksik|bulunamadi|gecersiz|dosya|klasor|hata|basarisiz|desteklenmiyor|tamponu|verisi|hedefi|metni|nesne)\b/i.test(
          r.text,
        ) && !turkishAllowlist[r.file]?.includes(r.text),
    ),
  ).toEqual([]);
});
it('every static Rust error literal has a Turkish UI translation or a reason', () => {
  const errors = rows.filter((r) => r.error && !r.file.startsWith('crates/cli/'));
  expect(errors.length).toBeGreaterThan(200);
  expect(errors.filter((r) => !(r.text in table) && !(r.text in errorAllowlist))).toEqual([]);
});

it('Rust lexer ignores comments and cfg(test) blocks but decodes production Unicode', () => {
  const fixture =
    '// "yorum ş"\nconst TEXT: &str = "İş"; #[cfg(test)] mod tests { fn check(){let s="ö { }";} } const RAW: &str = r#"ü"#;';
  const values = JSON.parse(
    execFileSync(
      'python',
      [
        '-X',
        'utf8',
        '-c',
        "import sys,json;sys.path.insert(0,'scripts');from rust_messages import production;print(json.dumps([v for k,v,_ in production(sys.stdin.read()) if k=='string']))",
      ],
      { cwd: root, input: fixture, encoding: 'utf8' },
    ),
  );
  expect(values).toEqual(['İş', 'ü']);
});

it('inventories return Err, local err helpers and backend display text', () => {
  const fixture =
    'fn run(){return Err("Shortcut length".into()); let e=err("WebP chunk size"); let skip=Some("known output version"); let notice="Data types may change"; Conversion{message:format!("Output verified. {notice}")}; store.status(1,"retrying","waiting for input");}';
  const values: Row[] = JSON.parse(
    execFileSync(
      'python',
      [
        '-X',
        'utf8',
        '-c',
        "import sys,json;sys.path.insert(0,'scripts');from rust_messages import inspect;print(json.dumps(inspect(sys.stdin.read(),'fixture.rs')))",
      ],
      { cwd: root, input: fixture, encoding: 'utf8' },
    ),
  );
  expect(values.filter((r) => r.error).map((r) => r.text)).toEqual([
    'Shortcut length',
    'WebP chunk size',
  ]);
  expect(values.filter((r) => r.display).map((r) => r.text)).toEqual([
    'known output version',
    'Data types may change',
    'Output verified. {notice}',
    'retrying',
    'waiting for input',
  ]);
});
it('every backend job, automation and engine display literal has a Turkish translation or a specific technical exemption', () => {
  const display = rows.filter((r) => r.display && !r.file.startsWith('crates/cli/'));
  expect(display.length).toBeGreaterThan(25);
  expect(display.filter((r) => !(r.text in table) && !(r.text in displayAllowlist))).toEqual([]);
});
const displayAllowlist: Record<string, string> = {
  '; ': 'Formatting separator for archive warning entries; no prose.',
  '--enable-nonfree': 'Upstream FFmpeg command-line flag inspected to identify its license.',
  '--enable-gpl': 'Upstream FFmpeg command-line flag inspected to identify its license.',
  '--enable-version3': 'Upstream FFmpeg command-line flag inspected to identify its license.',
  'LGPL-3.0-or-later': 'Upstream SPDX license identifier.',
  'MPL-2.0 / LGPL-3.0-or-later': 'Upstream SPDX license identifiers.',
  'MP4,MOV,MKV,AVI,WebM,WMV,FLV,MPEG,TS,MP3,WAV,FLAC,AAC,M4A,ALAC,OGG,OPUS,AIFF,WMA':
    'File format identifiers, not prose.',
  PDF: 'File format identifier, not prose.',
  'DOCX,DOC,ODT,RTF,PPTX,XLSX,PDF': 'File format identifiers, not prose.',
  'Markdown,DOCX,HTML,TXT': 'File format identifiers, not prose.',
  'https://www.gyan.dev/ffmpeg/builds/': 'Upstream official URL.',
  'https://github.com/bblanchon/pdfium-binaries': 'Upstream official URL.',
  'https://www.libreoffice.org/download/download-libreoffice/': 'Upstream official URL.',
  'https://pandoc.org/installing.html': 'Upstream official URL.',
  'https://github.com/LibreDWG/libredwg/releases': 'Upstream official URL.',
  'https://pypi.org/project/pillow-heif/1.9.0/': 'Upstream official distribution URL.',
  'DWG,DXF': 'File format identifiers, not prose.',
  'HEIC,HEIF': 'File format identifiers, not prose.',
  'Transparency is flattened onto white; lossy':
    'Registry catalog note: UI does not render catalog.presets reasons; approved i18n copy is used instead.',
  'Pixel lossless; file size may increase':
    'Registry catalog note: UI does not render catalog.presets reasons; approved i18n copy is used instead.',
  '8 bit; quality or lossless mode':
    'Registry catalog note: UI does not render catalog.presets reasons; approved i18n copy is used instead.',
};
