import { expect, it } from 'vitest';
import { shortenPaths } from './displayPaths';
const roots = [
  { name: 'USERPROFILE', path: 'C:\\Users\\Example User' },
  { name: 'APPDATA', path: 'C:\\Users\\Example User\\AppData\\Roaming' },
  { name: 'LOCALAPPDATA', path: 'C:\\Users\\Example User\\AppData\\Local' },
  { name: 'TEMP', path: 'C:\\Users\\Example User\\AppData\\Local\\Temp\\' },
  { name: 'ProgramFiles', path: 'C:\\Program Files' },
];
it('shortens the longest known root first with Windows case/separator semantics', () => {
  expect(shortenPaths('C:\\Users\\Example User\\AppData\\Local\\Temp\\probe.log', roots)).toBe(
    '%TEMP%\\probe.log',
  );
  expect(
    shortenPaths('c:/USERS/EXAMPLE USER/AppData/Local/Convertine/engines/ffmpeg.exe', roots),
  ).toBe('%LOCALAPPDATA%/Convertine/engines/ffmpeg.exe');
  expect(
    shortenPaths(
      '"C:\\Program Files\\Tool\\engine.exe"; C:\\Users\\Example User\\AppData\\Roaming\\Convertine',
      roots,
    ),
  ).toBe('"%ProgramFiles%\\Tool\\engine.exe"; %APPDATA%\\Convertine');
  expect(shortenPaths('C:\\Users\\Example User', roots)).toBe('%USERPROFILE%');
});
it('handles extended-length paths and JSON-escaped logs without changing the input', () => {
  const value = String.raw`\\?\C:\Users\Example User\AppData\Local\engine.exe`;
  expect(shortenPaths(value, roots)).toBe('%LOCALAPPDATA%\\engine.exe');
  const log = JSON.stringify({
    path: 'C:\\Users\\Example User\\AppData\\Local\\engine.exe',
    note: 'C:\\Users\\Example User\\photo.png',
  });
  expect(JSON.parse(shortenPaths(log, roots))).toEqual({
    path: '%LOCALAPPDATA%\\engine.exe',
    note: '%USERPROFILE%\\photo.png',
  });
  expect(value).toContain('Example User');
});
it('does not match sibling directories, URLs, relative paths or placeholder text', () => {
  for (const text of [
    'C:\\Users\\Example Username\\a',
    'C:\\Program Files Extra\\a',
    'https://host/C:/Users/Example User/a',
    'relative\\file',
    '%TEMP%\\a',
  ])
    expect(shortenPaths(text, roots)).toBe(text);
  expect(shortenPaths('D:\\Other\\a', roots)).toBe('D:\\Other\\a');
  expect(shortenPaths('C:\\Users\\Example User\\a', [{ name: 'BAD', path: '' }])).toBe(
    'C:\\Users\\Example User\\a',
  );
});

it('treats punctuation in folder names literally and supports UNC profile roots', () => {
  const network = [{ name: 'USERPROFILE', path: String.raw`\\server\profiles\A.Name (Home)` }];
  expect(shortenPaths(String.raw`\\server\profiles\A.Name (Home)\file.txt`, network)).toBe(
    String.raw`%USERPROFILE%\file.txt`,
  );
  expect(shortenPaths(String.raw`\\?\UNC\server\profiles\A.Name (Home)\file.txt`, network)).toBe(
    String.raw`%USERPROFILE%\file.txt`,
  );
  expect(shortenPaths(String.raw`\\server\profiles\AxName (Home)\file.txt`, network)).toBe(
    String.raw`\\server\profiles\AxName (Home)\file.txt`,
  );
});

it('shortens roots beside diagnostic/CLI punctuation and file URLs', () => {
  const roots = [{ name: 'USERPROFILE', path: String.raw`C:\Users\Alice` }];
  const cases: [string, string][] = [
    ['failed to open `C:\\Users\\Alice\\a.png`', 'failed to open `%USERPROFILE%\\a.png`'],
    [String.raw`home is C:\Users\Alice, missing`, 'home is %USERPROFILE%, missing'],
    [String.raw`dir (C:\Users\Alice)`, 'dir (%USERPROFILE%)'],
    [String.raw`C:\Users\Alice.`, '%USERPROFILE%.'],
    [String.raw`PATH=C:\x;C:\Users\Alice\bin`, String.raw`PATH=C:\x;%USERPROFILE%\bin`],
    [String.raw`at <C:\Users\Alice\a>`, 'at <%USERPROFILE%\\a>'],
    [String.raw`error|C:\Users\Alice\x`, 'error|%USERPROFILE%\\x'],
    [String.raw`error_C:\Users\Alice\x`, 'error_%USERPROFILE%\\x'],
    [String.raw`x->C:\Users\Alice\x`, 'x->%USERPROFILE%\\x'],
    [String.raw`-oC:\Users\Alice\out`, '-o%USERPROFILE%\\out'],
    ['file:///C:/Users/Alice/a.png', 'file:///%USERPROFILE%/a.png'],
  ];
  for (const [text, expected] of cases) expect(shortenPaths(text, roots), text).toBe(expected);
  for (const end of ['`', '<', '>', '|', '*', '?', ',', ';', ')', ']', '}'])
    expect(shortenPaths(String.raw`C:\Users\Alice` + end, roots)).toBe('%USERPROFILE%' + end);
  expect(shortenPaths(String.raw`C:\Users\Alice. next`, roots)).toBe('%USERPROFILE%. next');
  expect(shortenPaths(String.raw`C:\Users\Alice.Other`, roots)).toBe(
    String.raw`C:\Users\Alice.Other`,
  );
  expect(
    shortenPaths(String.raw`C:\Users\Al Smith`, [
      { name: 'USERPROFILE', path: String.raw`C:\Users\Al` },
    ]),
  ).toBe(String.raw`C:\Users\Al Smith`);
});

it('does not treat an HTTP authority as a slash-form UNC path', () => {
  const roots = [{ name: 'USERPROFILE', path: String.raw`\\server\profiles\Example` }];
  const url = 'https://server/profiles/Example/help';
  expect(shortenPaths(url, roots)).toBe(url);
  expect(shortenPaths('file://server/profiles/Example/help', roots)).toBe(
    'file://server/profiles/Example/help',
  );
});
