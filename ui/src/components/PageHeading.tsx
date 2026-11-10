import { Moon, Sun } from 'lucide-react';
import type { ReactNode } from 'react';
import type { Workspace } from '../hooks/useWorkspace';
import { tr as t } from '../i18n';
export default function PageHeading({ w, children }: { w: Workspace; children: ReactNode }) {
  return (
    <header className="page-heading topbar">
      {children}
      <div className="topbar-right">
        <button
          className="icon-button"
          aria-label={w.theme === 'dark' ? t.light : t.dark}
          title={w.theme === 'dark' ? t.light : t.dark}
          onClick={() => w.setTheme(w.theme === 'dark' ? 'light' : 'dark')}
        >
          {w.theme === 'dark' ? <Sun size={22} /> : <Moon size={22} />}
        </button>
      </div>
    </header>
  );
}
