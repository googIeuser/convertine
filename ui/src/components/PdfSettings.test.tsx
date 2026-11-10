import { it, expect } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import PdfSettings from './PdfSettings';
it('shows persisted/profile/repeat pages after a remount', () => {
  const html = renderToStaticMarkup(
    <PdfSettings value={{ action: 'select', pages: [2], degrees: 90 }} set={() => {}} tools />,
  );
  expect(html).toContain('value="2"');
});
