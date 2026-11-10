import type { Preferences } from './preferences';
type Appearance = Pick<Preferences, 'theme' | 'accent' | 'jobs'>;
export type Immediate = Appearance & Pick<Preferences, 'language'>;
export function initialAppearance(
  cache: { theme: string | null; accent: string | null },
  saved?: Preferences,
): Appearance {
  if (saved) return { theme: saved.theme, accent: saved.accent, jobs: saved.jobs };
  return {
    theme: cache.theme === 'light' ? 'light' : 'dark',
    accent: cache.accent && /^#[0-9a-f]{6}$/i.test(cache.accent) ? cache.accent : '#6750A4',
    jobs: 2,
  };
}
export type PreferenceSave = { preferences: Preferences; warnings: string[] };
export function createPreferenceSession(
  write: {
    save: (p: Preferences) => Promise<PreferenceSave>;
    update: (patch: Partial<Immediate>) => Promise<PreferenceSave>;
  },
  accept: (p: Preferences) => void,
  warn: (messages: string[]) => void = () => {},
) {
  let saved: Preferences | null = null;
  let queue = Promise.resolve();
  const enqueue = <T>(operation: () => Promise<T>) => {
    const task = queue.then(operation);
    queue = task.then(
      () => {},
      () => {},
    );
    return task;
  };
  const publish = (p: Preferences) => {
    saved = structuredClone(p);
    accept(p);
    return p;
  };
  const commit = (operation: (base: Preferences) => Promise<PreferenceSave>) =>
    enqueue(async () => {
      if (!saved) throw new Error('Preferences not loaded');
      const result = await operation(saved);
      publish(result.preferences);
      warn(result.warnings);
      return result.preferences;
    });
  return {
    // Queue the read itself: an already-started fetch could contain a stale snapshot.
    load(read: () => Promise<Preferences>) {
      return enqueue(async () => publish(await read()));
    },
    update(patch: Partial<Immediate>) {
      return commit(() => write.update(patch));
    },
    save(draft: Preferences) {
      return commit((base) =>
        write.save({
          ...draft,
          theme: base.theme,
          accent: base.accent,
          jobs: base.jobs,
          language: base.language,
        }),
      );
    },
  };
}
export function applyImmediatePreferences(
  draft: Preferences | null,
  saved: Preferences,
): Preferences {
  if (!draft) return saved;
  if (
    draft.theme === saved.theme &&
    draft.accent === saved.accent &&
    draft.jobs === saved.jobs &&
    draft.language === saved.language
  )
    return draft;
  return {
    ...draft,
    theme: saved.theme,
    accent: saved.accent,
    jobs: saved.jobs,
    language: saved.language,
  };
}
