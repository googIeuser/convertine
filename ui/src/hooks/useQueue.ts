import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useCallback, useEffect, useState } from 'react';
import type { JobPage, QueueView } from '../model';
export const PAGE_SIZE = 100;
const empty: JobPage = { rows: [], counts: {}, total: 0, offset: 0 };
export function useQueue(view: QueueView, onError: (e: unknown) => void) {
  const [data, setData] = useState<JobPage>(empty),
    [offset, setOffset] = useState(0),
    [revision, setRevision] = useState(0);
  const refresh = useCallback(async () => {
    setRevision((n) => n + 1);
  }, []);
  useEffect(() => {
    setOffset(0);
  }, [view]);
  useEffect(() => {
    let disposed = false;
    void invoke<JobPage>('queue_page', { view, offset, limit: PAGE_SIZE })
      .then((page) => {
        if (disposed) return;
        if (offset > 0 && offset >= page.total) {
          setOffset(Math.max(0, Math.floor((page.total - 1) / PAGE_SIZE) * PAGE_SIZE));
          return;
        }
        setData(page);
      })
      .catch((e) => {
        if (!disposed) onError(e);
      });
    return () => {
      disposed = true;
    };
    // onError displays errors and does not define a query.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, offset, revision]);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined,
      disposed = false;
    const off = listen('queue-changed', () => {
      if (!disposed && timer === undefined)
        timer = setTimeout(() => {
          timer = undefined;
          void refresh();
        }, 200);
    });
    return () => {
      disposed = true;
      if (timer !== undefined) clearTimeout(timer);
      void off.then((f) => f());
    };
  }, [refresh]);
  const action = async (id: number, action: string) => {
    try {
      await invoke('queue_action', { id, action });
      await refresh();
    } catch (e) {
      onError(e);
    }
  };
  const activeCount = ['queued', 'running', 'paused'].reduce(
    (n, s) => n + (data.counts[s] ?? 0),
    0,
  );
  return { data, offset, setOffset, refresh, action, activeCount };
}
