import { it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import PdfSettings, { documentPages } from './PdfSettings';
it('treats document → PNG/JPEG/TIFF as page rendering only for document sources', () => {
  expect(documentPages(['pptx'], 'png')).toBe(true);
  expect(documentPages(['docx', 'xlsx'], 'jpeg')).toBe(true);
  expect(documentPages(['txt'], 'tiff')).toBe(true);
  expect(documentPages(['pptx'], 'pdf')).toBe(false);
  expect(documentPages(['pptx'], 'webp')).toBe(false);
  expect(documentPages(['pptx', 'png'], 'png')).toBe(false);
  expect(documentPages(['pdf'], 'png')).toBe(false);
  expect(documentPages([undefined], 'png')).toBe(false);
  expect(documentPages([], 'png')).toBe(false);
});
it('shows persisted/profile/repeat pages after a remount', () => {
  const html = renderToStaticMarkup(
    <PdfSettings value={{ action: 'select', pages: [2], degrees: 90 }} set={() => {}} tools />,
  );
  expect(html).toContain('value="2"');
});
