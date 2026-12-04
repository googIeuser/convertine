import {
  canReuseFiles,
  homePicker,
  homeFlowOptions,
  repeatDraft,
  type HomeFlow,
  type RecentJob,
} from '../lib/home';
import {
  applyImmediatePreferences,
  createPreferenceSession,
  initialAppearance,
  type PreferenceSave,
} from '../lib/preferenceSession';
import { applyTheme } from '../lib/theme';
import { tr as t, setLanguage } from '../i18n';
import { type Preferences, structuredOutput } from '../lib/preferences';
import { profileStem, type Profile } from '../lib/profiles';
import { documentPages, parsePdfPages } from '../components/PdfSettings';
import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open } from '@tauri-apps/plugin-dialog';
import { startTransition, useEffect, useMemo, useState, useRef } from 'react';
import {
  queueViewForPage,
  commonTargets,
  canMergePhotos,
  defaultOutput,
  defaults,
  type FileRow,
  type Format,
  type Options,
  type Request,
} from '../model';

import type { JobSummary } from '../model';
import { useQueue } from './useQueue';
type Catalog = {
  max_workers: number;
  presets: { id: string; name: string; target: string; available: boolean; reason: string }[];
};
export function useWorkspace() {
  const [preferenceWarnings, setPreferenceWarnings] = useState<string[]>([]);
  const [enginesRequested, setEnginesRequested] = useState(false);
  const [startupNotice, setStartupNotice] = useState(false);
  const [savedPreferences, setSavedPreferences] = useState<Preferences | null>(null);
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  const [batchRoot, setBatchRoot] = useState('');
  const [activeProfile, setActiveProfile] = useState<Profile | null>(null);
  const inspectionIds = useRef(new Set<string>());
  const [submittedIds, setSubmittedIds] = useState(new Set<number>());
  const [batchNotice, setBatchNotice] = useState(0);
  const [page, setPage] = useState(0),
    [files, setFileRows] = useState<FileRow[]>([]),
    [catalog, setCatalog] = useState<Catalog>({ max_workers: 4, presets: [] });
  const [target, setTarget] = useState<Format>('jxl'),
    [options, setOptions] = useState<Options>(defaults),
    [output, setOutput] = useState(''),
    [conflict, setConflict] = useState<Request['conflict']>('rename'),
    [merge, setMerge] = useState(false);
  const [previewPath, setPreviewPath] = useState('');
  const [error, setError] = useState(''),
    [busy, setBusy] = useState(false),
    [adding, setAdding] = useState(false),
    [drag, setDrag] = useState(false);
  const initial = useRef(
    initialAppearance({
      theme: localStorage.getItem('theme'),
      accent: localStorage.getItem('accent'),
    }),
  );
  const [theme, applyThemeState] = useState(initial.current.theme);
  const [accent, applyAccentState] = useState(initial.current.accent);
  const [concurrency, applyConcurrencyState] = useState(initial.current.jobs);
  const [session] = useState(() =>
    createPreferenceSession(
      {
        save: (p) => invoke<PreferenceSave>('preferences_save', { preferences: p }),
        update: (patch) => invoke<PreferenceSave>('appearance_set', { patch }),
      },
      (p) => {
        const appearance = initialAppearance(initial.current, p);
        setSavedPreferences(p);
        setLanguage(p.language);
        setPreferences((old) => applyImmediatePreferences(old, p));
        applyThemeState(appearance.theme);
        applyAccentState(appearance.accent);
        applyConcurrencyState(appearance.jobs);
        // Cache only accepted backend values, including the complete computed scheme.
        localStorage.setItem('theme', p.theme);
        localStorage.setItem('accent', p.accent);
        applyTheme(p.accent, p.theme);
      },
      setPreferenceWarnings,
    ),
  );
  const setTheme = (value: 'dark' | 'light') => void session.update({ theme: value }).catch(fail);
  const setAccent = (value: string) => void session.update({ accent: value }).catch(fail);
  const setConcurrency = (value: number) => void session.update({ jobs: value }).catch(fail);
  const setUiLanguage = (value: Preferences['language']) =>
    void session.update({ language: value }).catch(fail);
  useEffect(() => {
    let active = true;
    void invoke<boolean>('startup_notice').then(setStartupNotice).catch(fail);
    void session
      .load(() => invoke<Preferences>('preferences_get'))
      .then((p) => {
        if (!active) return;
        setOptions(p.codec);
        setOutput(p.output_dir ?? '');
        setConflict(p.conflict);
      })
      .catch(fail);
    return () => {
      active = false;
    };
  }, []);
  const resetPages = () =>
    setOptions((old) => ({
      ...old,
      pdf: {
        ...old.pdf,
        action: old.pdf?.action ?? null,
        degrees: old.pdf?.degrees ?? 90,
        pages: [],
        page_text: '',
      },
    }));
  const setFiles: typeof setFileRows = (next) => {
    resetPages();
    setSubmittedIds(new Set());
    if (Array.isArray(next) && !next.length) setBatchRoot('');
    setFileRows(next);
  };
  const targets = useMemo(() => commonTargets(files), [files]);
  const queue = useQueue(queueViewForPage(page, getCurrentWindow().label === 'quick'), fail);
  const jobs = queue.data.rows;
  const statusByPath = useMemo(() => {
    const m = new Map<string, JobSummary>();
    for (const j of jobs)
      if (submittedIds.has(j.id) && j.to === target && !m.has(j.first_input))
        m.set(j.first_input, j);
    return m;
  }, [jobs, submittedIds, target]);
  function fail(e: unknown) {
    setError(String(e));
  }
  const refresh = queue.refresh;
  async function add(paths: string[], folderAsItem = false, replace = false): Promise<FileRow[]> {
    const collected: FileRow[] = [];
    if (!paths.length) return [];
    const operationId = crypto.randomUUID();
    inspectionIds.current.add(operationId);
    resetPages();
    setSubmittedIds(new Set());
    setBatchNotice(0);
    setBusy(true);
    setError('');
    setPage(1);
    try {
      const onBatch = new Channel<FileRow[]>();
      onBatch.onmessage = (rows) => {
        collected.push(...rows);
        if (!replace)
          startTransition(() =>
            setFileRows((old) => [...new Map([...old, ...rows].map((f) => [f.path, f])).values()]),
          );
      };
      await invoke('inspect_files', {
        paths,
        onBatch,
        folderAsItem,
        operationId,
      });
      if (replace) setFileRows(collected);
      if (
        !folderAsItem &&
        paths.length === 1 &&
        collected.length &&
        collected.every((f) =>
          f.path
            .replaceAll('\\', '/')
            .toLowerCase()
            .startsWith(paths[0].replaceAll('\\', '/').replace(/\/$/, '').toLowerCase() + '/'),
        )
      )
        setBatchRoot(paths[0]);
      return collected;
    } catch (e) {
      fail(e);
      return [];
    } finally {
      inspectionIds.current.delete(operationId);
      setBusy(inspectionIds.current.size > 0);
    }
  }
  // Included only in the explicitly flagged WebDriver build, never the normal release bundle.
  useEffect(() => {
    if (import.meta.env.VITE_GUI_SMOKE === '1') {
      Object.assign(window, { __CONVERTINE_SMOKE__: { addFiles: add, setOutput } });
      return () => {
        Reflect.deleteProperty(window, '__CONVERTINE_SMOKE__');
      };
    }
    // The hook deliberately uses the same mounted command path as native file selection.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    const reload = (event: StorageEvent) => {
      if (event.key === 'material-scheme' || event.key === 'language')
        void session.load(() => invoke<Preferences>('preferences_get')).catch(fail);
    };
    window.addEventListener('storage', reload);
    return () => window.removeEventListener('storage', reload);
  }, [session]);
  useEffect(() => {
    if (targets.length && !targets.includes(target)) setTarget(targets[0]);
  }, [targets, target]);
  useEffect(() => {
    void invoke<Catalog>('capabilities')
      .then((c) => {
        setCatalog(c);
      })
      .catch(fail);
    const drop = getCurrentWindow().onDragDropEvent((e) => {
      setDrag(e.payload.type === 'over' || e.payload.type === 'enter');
      if (e.payload.type === 'drop') void add(e.payload.paths);
    });
    return () => {
      void drop.then((f) => f());
    };
    // Native listeners live for the window lifetime; setters use functional updates.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  function openEngines() {
    setEnginesRequested(true);
    setPage(6);
  }
  async function startHomeFlow(flow: HomeFlow) {
    try {
      const reuse = canReuseFiles(files, flow.sources, flow.target);
      if (!reuse) {
        const picker = homePicker(flow.sources);
        const paths = await open(picker);
        if (!paths) return;
        const rows = await add(Array.isArray(paths) ? paths : [paths], picker.directory, true);
        if (!canReuseFiles(rows, flow.sources, flow.target)) {
          fail(t.flowUnsupported);
          return;
        }
      }
      setActiveProfile(null);
      setOptions(homeFlowOptions(reuse, options, savedPreferences?.codec));
      if (!reuse) setBatchRoot('');
      setMerge(flow.target === 'pdf' && !flow.sources.includes('pdf'));
      setTarget(flow.target);
      setPage(1);
    } catch (e) {
      fail(e);
    }
  }
  async function repeatJob(recent: RecentJob) {
    const rows = await add(recent.job.request.inputs, false, true);
    const draft = repeatDraft(recent.job.request);
    setActiveProfile(null);
    setOptions(draft.options);
    setOutput(draft.output);
    setConflict(draft.conflict);
    setTarget(draft.target);
    setMerge(draft.merge);
    setBatchRoot(draft.batchRoot);
    setPage(1);
    if (!rows.length) fail(t.flowUnsupported);
  }
  async function pick(folder = false) {
    try {
      const paths = await open({ multiple: !folder, directory: folder });
      if (paths) {
        if (folder) setBatchRoot(Array.isArray(paths) ? paths[0] : paths);
        await add(Array.isArray(paths) ? paths : [paths]);
      }
    } catch (e) {
      fail(e);
    }
  }
  async function pickArchiveFolder() {
    try {
      const p = await open({ directory: true });
      if (typeof p === 'string') await add([p], true);
    } catch (e) {
      fail(e);
    }
  }
  async function chooseOutput() {
    try {
      const p = await open({ directory: true });
      if (typeof p === 'string') setOutput(p);
    } catch (e) {
      fail(e);
    }
  }
  async function submit() {
    if (!files.length || !targets.includes(target)) return;
    setAdding(true);
    setError('');
    try {
      const selected = files.filter((f) => !f.error && f.info && f.targets.includes(target));
      if (!selected.length) return;
      setBatchNotice(files.length - selected.length);
      const sourcePdf = selected.every((f) => f.info?.format === 'pdf');
      const paged =
        sourcePdf ||
        documentPages(
          selected.map((f) => f.info?.format),
          target,
        );
      if (
        paged &&
        parsePdfPages(options.pdf?.page_text ?? options.pdf?.pages.join(',') ?? '') === null
      )
        throw new Error(t.pdfPages);
      const action = options.pdf?.action ?? 'merge';
      const base = {
        to: target,
        options: {
          ...options,
          pdf: {
            pages: paged ? (options.pdf?.pages ?? []) : [],
            degrees: options.pdf?.degrees ?? 90,
            action: sourcePdf && target === 'pdf' ? action : null,
          },
        },
        conflict,
      };
      const requests: Request[] =
        target === 'pdf' && (sourcePdf ? action === 'merge' : merge && canMergePhotos(selected))
          ? [
              {
                ...base,
                inputs: selected.map((f) => f.path),
                output_dir:
                  output ||
                  (batchRoot ? batchRoot + '/Convertine Output' : defaultOutput(selected[0].path)),
              },
            ]
          : selected.map((f) => ({
              ...base,
              inputs: [f.path],
              output_dir:
                output || (batchRoot ? batchRoot + '/Convertine Output' : defaultOutput(f.path)),
            }));
      if (preferences?.keep_structure && batchRoot)
        for (const r of requests) {
          if (r.inputs.length === 1)
            r.output_dir = structuredOutput(batchRoot, r.inputs[0], r.output_dir);
        }
      if (activeProfile) {
        if (selected.some((f) => !f.info || !activeProfile.filters.includes(f.info.format)))
          throw new Error(t.profileFilterError);
        for (const r of requests) {
          r.options = {
            ...r.options,
            output_stem: profileStem({ ...activeProfile, to: target }, r.inputs[0]),
          };
        }
      }
      const ids = await invoke<number[]>('enqueue', { requests });
      setSubmittedIds(new Set(ids));
      await refresh();
      setPage(2);
    } catch (e) {
      fail(e);
    } finally {
      setAdding(false);
    }
  }
  const opt = <K extends keyof Options>(k: K, v: Options[K]) =>
    setOptions((o) => ({ ...o, [k]: v }));
  return {
    batchNotice,
    savePreferences: session.save,
    enginesRequested,
    setEnginesRequested,
    openEngines,
    startHomeFlow,
    repeatJob,
    savedPreferences,
    preferenceWarnings,
    setUiLanguage,
    setSavedPreferences,
    startupNotice,
    preferences,
    setPreferences,
    addPaths: add,
    activeProfile,
    applyProfile: (p: Profile | null) => {
      setActiveProfile(p);
      if (p) {
        setTarget(p.to);
        setOptions(p.options);
        setOutput(p.output_dir ?? '');
        setConflict(p.conflict);
        setPage(1);
      }
    },
    setOptions,
    setOutput,
    cancelInspect: () =>
      Promise.all(
        [...inspectionIds.current].map((id) => invoke('cancel_operation', { id }).catch(fail)),
      ),
    previewPath,
    setPreviewPath,
    page,
    setPage,
    files,
    setFiles,
    catalog,
    target,
    setTarget,
    options,
    output,
    conflict,
    setConflict,
    merge,
    setMerge,
    error,
    setError,
    busy,
    adding,
    drag,
    theme,
    setTheme,
    accent,
    setAccent,
    concurrency,
    setConcurrency,
    targets,
    statusByPath,
    fail,
    pick,
    chooseOutput,
    pickArchiveFolder,
    submit,
    opt,
    queue,
  };
}
export type Workspace = ReturnType<typeof useWorkspace>;
