import PageHeading from '../components/PageHeading';
import { ListOrdered, Plus } from 'lucide-react';
import JobRow from '../components/JobRow';
import VirtualList from '../components/VirtualList';
import { PAGE_SIZE } from '../hooks/useQueue';
import type { Workspace } from '../hooks/useWorkspace';
import { tr as t } from '../i18n';
export default function Jobs({ w }: { w: Workspace }) {
  const { page, setPage, queue, fail } = w;
  const { data, offset, setOffset, action } = queue;
  return (
    <>
      <PageHeading w={w}>
        <div>
          <h1>{t.nav[page]}</h1>
          <p>{page === 2 ? t.queueSub : t.historySub}</p>
        </div>
        <button className="button" onClick={() => setPage(1)}>
          <Plus size={16} />
          {t.convert}
        </button>
      </PageHeading>
      <div className="jobs-panel">
        {data.rows.length ? (
          <VirtualList
            items={data.rows}
            row={(job) => <JobRow job={job} action={action} fail={fail} />}
            height={72}
          />
        ) : (
          <div className="empty-state">
            <ListOrdered size={36} strokeWidth={1} />
            <h3>{page === 2 ? t.emptyQueue : t.emptyHistory}</h3>
          </div>
        )}
      </div>
      <div className="pagination" hidden={data.total <= PAGE_SIZE}>
        <button
          className="button"
          disabled={offset === 0}
          onClick={() => setOffset(Math.max(0, offset - PAGE_SIZE))}
        >
          {t.previous}
        </button>
        <span>
          {data.total ? offset + 1 : 0}–{Math.min(offset + PAGE_SIZE, data.total)} / {data.total}
        </span>
        <button
          className="button"
          disabled={offset + PAGE_SIZE >= data.total}
          onClick={() => setOffset(offset + PAGE_SIZE)}
        >
          {t.next}
        </button>
      </div>
      <div className="footnote">{t.queueNote}</div>
    </>
  );
}
