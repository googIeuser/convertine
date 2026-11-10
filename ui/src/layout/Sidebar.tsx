import BrandMark from '../components/BrandMark';
import { getVersion } from '@tauri-apps/api/app';
import { useEffect, useState } from 'react';
import {
  ArrowRightLeft,
  History,
  Home,
  ListOrdered,
  Settings2,
  Sparkles,
  Workflow,
} from 'lucide-react';
import { tr as t } from '../i18n';

const navIcons = [Home, ArrowRightLeft, ListOrdered, History, Sparkles, Workflow, Settings2];
export default function Sidebar({
  page,
  setPage,
  activeCount,
}: {
  page: number;
  setPage: (n: number) => void;
  activeCount: number;
}) {
  const [version, setVersion] = useState('');
  useEffect(() => {
    void getVersion()
      .then(setVersion)
      .catch(() => setVersion(''));
  }, []);
  return (
    <aside className="sidebar">
      <button className="brand" onClick={() => setPage(0)}>
        <span className="brand-icon">
          <BrandMark />
        </span>
        {t.app}
      </button>
      <nav>
        {t.nav.map((label, i) => {
          const Icon = navIcons[i];
          return (
            <button
              key={label}
              className={page === i ? 'nav-item active' : 'nav-item'}
              aria-current={page === i ? 'page' : undefined}
              onClick={() => setPage(i)}
            >
              <Icon size={22} />
              {label}
              {i === 2 && activeCount > 0 && <span className="count">{activeCount}</span>}
            </button>
          );
        })}
      </nav>
      <div className="sidebar-bottom">
        <small>{version && `v${version}`}</small>
      </div>
    </aside>
  );
}
