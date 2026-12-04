import { NumberField } from '../components/PreferenceRow';
import { displayText } from '../lib/displayPaths';
import { localizeMessage } from '../lib/messages';
import PageHeading from '../components/PageHeading';
import { profileLabel } from '../lib/profiles';
import CompressionAnalysis from '../components/CompressionAnalysis';
import PreviewPanel from '../components/PreviewPanel';
import '../preview.css';
import DataSettings, { dataDefaults } from '../components/DataSettings';
import PdfSettings, { documentPages, pdfDefaults, parsePdfPages } from '../components/PdfSettings';
import MediaSettings, { useMediaPlan } from '../components/MediaSettings';
import CategoryIcon from '../components/CategoryIcon';
import { isMedia, mediaDefaults } from '../lib/media';
import { pretty } from '../lib/format';
import * as Collapsible from '@radix-ui/react-collapsible';
import {
  ArrowDown,
  ArrowRight,
  ArrowRightLeft,
  ArrowUp,
  ChevronDown,
  FolderOpen,
  Layers3,
  LoaderCircle,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Upload,
  X,
} from 'lucide-react';
import { tr as t } from '../i18n';
import {
  canMergePhotos,
  isCad,
  isSpecialtyPhoto,
  move,
  name,
  type Format,
  type Options,
  type Request,
} from '../model';

import Dropdown from '../components/Dropdown';
import FileActions from '../components/FileActions';
import VirtualList from '../components/VirtualList';
import type { Workspace } from '../hooks/useWorkspace';
export default function Convert({ w }: { w: Workspace }) {
  const {
    files,
    setFiles,
    target,
    setTarget,
    options,
    output,
    conflict,
    setConflict,
    merge,
    setMerge,
    busy,
    adding,
    drag,
    targets,
    statusByPath,
    pick,
    chooseOutput,
    submit,
    opt,
  } = w;
  const previewInput = files.find((f) => f.path === w.previewPath)?.path ?? files[0]?.path;
  const previewOutput = previewInput
    ? (statusByPath.get(previewInput)?.output ?? undefined)
    : undefined;
  const sourcePdf = files.length > 0 && files.every((f) => f.info?.format === 'pdf');
  // DOCX/PPTX/XLSX… → PNG/JPEG/TIFF renders pages like a PDF source.
  const docPages = documentPages(
    files.map((f) => f.info?.format),
    target,
  );
  const paged = sourcePdf || docPages;
  const cad = files.some((f) => isCad(f.info?.format));
  const photo = files.some((f) => isSpecialtyPhoto(f.info?.format, target));
  const mergePhotos = target === 'pdf' && canMergePhotos(files);
  const media = files[0]?.info?.media;
  const mediaPlan = useMediaPlan(media, target, options.media ?? mediaDefaults);
  const fileActions = (
    <>
      <FileActions pick={pick} />
      <button className="button quiet" onClick={() => void w.pickArchiveFolder()}>
        {t.archiveFolder}
      </button>
    </>
  );
  const canAnalyze =
    files[0]?.info && ['png', 'jpeg', 'webp', 'jxl', 'tiff'].includes(files[0].info.format);
  return (
    <>
      <PageHeading w={w}>
        <div>
          <h1>{t.convert}</h1>
          <p>
            {files.length} {t.selected}
          </p>
        </div>
        <div className="button-group">{fileActions}</div>
      </PageHeading>
      {w.activeProfile && (
        <p className="subtle">
          {profileLabel(w.activeProfile)}{' '}
          <button className="button quiet" onClick={() => w.applyProfile(null)}>
            {t.profileDelete}
          </button>
        </p>
      )}
      <div className="engine-actions">
        {(w.files[0]?.recommendations ?? [])
          .filter((r) => w.targets.includes(r.target))
          .map((r) => (
            <button
              className="button quiet"
              key={r.target}
              title={t.recReasons[r.target]}
              onClick={() => {
                w.applyProfile(null);
                w.setTarget(r.target);
              }}
            >
              {r.target.toUpperCase()} · {t.recReasons[r.target]}
            </button>
          ))}
      </div>
      <div className="conversion-layout">
        <section className="file-panel">
          <div className="panel-heading">
            <span>
              <Layers3 size={17} />
              {t.name}
            </span>
            <button className="text-button" onClick={() => setFiles([])} disabled={!files.length}>
              {t.clear}
            </button>
          </div>
          {busy && (
            <div className="busy">
              <LoaderCircle className="spin" size={17} />
              {t.busy}
              <button className="text-button" onClick={() => void w.cancelInspect()}>
                {t.cancel}
              </button>
            </div>
          )}
          {files.length ? (
            <>
              <VirtualList
                items={files}
                height={72}
                row={(f, i) => (
                  <div className="file-row" onClick={() => w.setPreviewPath(f.path)}>
                    <span className="file-icon">
                      <CategoryIcon format={f.info?.format ?? 'png'} />
                    </span>
                    <div className="file-info">
                      <button
                        type="button"
                        className="file-name"
                        title={f.path}
                        aria-label={`${t.preview}: ${name(f.path)}`}
                      >
                        {name(f.path)}
                      </button>
                      <small>
                        {f.info
                          ? `${f.info.format.toUpperCase()} · ${f.info.media ? `${f.info.media.format.duration ?? '?'} ${t.secondsShort}` : `${f.info.width} × ${f.info.height}`} · ${pretty(f.info.bytes)}`
                          : localizeMessage(f.error)}
                      </small>
                      {f.info?.extension_mismatch && (
                        <span className="warning-text">{t.mismatch}</span>
                      )}
                      {statusByPath.get(f.path) && (
                        <small>{t.states[statusByPath.get(f.path)!.state]}</small>
                      )}
                    </div>
                    <div className="row-actions">
                      {target === 'pdf' && ((mergePhotos && merge) || sourcePdf) && (
                        <>
                          <button
                            className="icon-button"
                            title={t.up}
                            aria-label={t.up}
                            disabled={i === 0}
                            onClick={() => setFiles((old) => move(old, i, i - 1))}
                          >
                            <ArrowUp size={14} />
                          </button>
                          <button
                            className="icon-button"
                            title={t.down}
                            aria-label={t.down}
                            disabled={i === files.length - 1}
                            onClick={() => setFiles((old) => move(old, i, i + 1))}
                          >
                            <ArrowDown size={14} />
                          </button>
                        </>
                      )}
                      <button
                        className="icon-button"
                        title={t.remove}
                        aria-label={t.remove}
                        onClick={() => setFiles((old) => old.filter((x) => x.path !== f.path))}
                      >
                        <X size={15} />
                      </button>
                    </div>
                  </div>
                )}
              />
              <div className="panel-footer">
                {target === 'pdf' && ((mergePhotos && merge) || sourcePdf)
                  ? t.pdfOrder
                  : t.metadata}
              </div>
            </>
          ) : (
            <button className={'empty-files ' + (drag ? 'drag' : '')} onClick={() => void pick()}>
              <Upload size={30} strokeWidth={1.2} />
              <span>{t.drop}</span>
              <small>{t.dropSub}</small>
            </button>
          )}
          <PreviewPanel input={previewInput} output={previewOutput} />
        </section>
        <aside className="settings-panel">
          <div className="panel-heading">
            <span>
              <SlidersHorizontal size={17} />
              {t.optionsTitle}
            </span>
            <ArrowRight size={17} />
          </div>
          <div className="settings-body">
            <label>{t.target}</label>
            <Dropdown
              label={t.target}
              value={targets.includes(target) ? target : ''}
              onChange={(s) => setTarget(s as Format)}
              items={targets.map((f) => ({ value: f, label: f.toUpperCase() }))}
            />
            {files.length > 0 && !targets.length && (
              <small className="warning-text">{t.unsupported}</small>
            )}
            {media && isMedia(target) && (
              <div className="media-plan">
                {mediaPlan.error ? (
                  <small role="alert">{localizeMessage(mediaPlan.error)}</small>
                ) : (
                  <strong>
                    {mediaPlan.plan?.mode === 'remux' ? t.mediaRemux : t.mediaTranscode}
                  </strong>
                )}
              </div>
            )}
            {cad && <small>{t.cadConversionHint}</small>}
            {photo && <small>{t.specialtyPhotoHint}</small>}
            {mergePhotos && (
              <label className="checkbox">
                <input
                  type="checkbox"
                  checked={merge}
                  onChange={(e) => setMerge(e.target.checked)}
                />
                {t.pdfMerge}
              </label>
            )}
            {paged && (
              <PdfSettings
                value={options.pdf ?? pdfDefaults}
                tools={sourcePdf && target === 'pdf'}
                set={(v) => opt('pdf', v)}
                notice={docPages ? t.documentPagesNotice : t.pdfToolNotice}
              />
            )}
            <label>{t.output}</label>
            <button className="folder-picker" onClick={() => void chooseOutput()}>
              <FolderOpen size={17} />
              <span title={output}>{displayText(output || t.autoOutput)}</span>
            </button>
            <Collapsible.Root className="advanced">
              <Collapsible.Trigger className="advanced-trigger">
                <Settings2 size={16} />
                {t.advanced}
                <ChevronDown size={15} />
              </Collapsible.Trigger>
              <Collapsible.Content className="advanced-content">
                {files[0]?.info && (
                  <DataSettings
                    source={files[0].info.format}
                    target={target}
                    value={options.data ?? dataDefaults}
                    set={(v) => opt('data', v)}
                  />
                )}
                {media && isMedia(target) && (
                  <MediaSettings
                    hardware={w.preferences?.hardware ?? false}
                    info={media}
                    target={target}
                    options={options.media ?? mediaDefaults}
                    set={(m) => opt('media', m)}
                    plan={mediaPlan.plan}
                  />
                )}
                {target === 'jxl' && (
                  <>
                    <label>{t.jxlMode}</label>
                    <Dropdown
                      label={t.jxlMode}
                      value={options.jxl_mode}
                      onChange={(v) => opt('jxl_mode', v as Options['jxl_mode'])}
                      items={[
                        { value: 'reconstruction', label: t.reconstruction },
                        { value: 'pixel_lossless', label: t.pixelLossless },
                        { value: 'lossy', label: t.lossy },
                      ]}
                    />
                    <small>{t.modeHint}</small>
                    <label className="range-label">
                      {t.effort}
                      <b>{options.effort}</b>
                    </label>
                    <input
                      aria-label={t.effort}
                      type="range"
                      min="1"
                      max="9"
                      value={options.effort}
                      onChange={(e) => opt('effort', Number(e.target.value))}
                    />
                  </>
                )}
                {(['webp', 'jxl'].includes(target) || (photo && options.lossless)) && (
                  <label className="checkbox">
                    <input
                      type="checkbox"
                      checked={options.lossless}
                      onChange={(e) => opt('lossless', e.target.checked)}
                    />
                    {t.lossless}
                  </label>
                )}
                {!paged && ['jpeg', 'webp', 'jxl', 'avif'].includes(target) && (
                  <>
                    <label className="range-label">
                      {t.quality}
                      <b>{options.quality}</b>
                    </label>
                    <input
                      aria-label={t.quality}
                      type="range"
                      min="1"
                      max="100"
                      value={options.quality}
                      onChange={(e) => opt('quality', Number(e.target.value))}
                    />
                  </>
                )}
                {((target === 'pdf' && !cad) || paged) && (
                  <>
                    <label>{t.dpi}</label>
                    <NumberField
                      label={t.dpi}
                      min={paged ? 36 : 10}
                      max={paged ? 1200 : 2400}
                      value={options.dpi}
                      onChange={(v) => opt('dpi', v)}
                    />
                  </>
                )}
                {!media &&
                  !docPages &&
                  ['png', 'jpeg', 'webp', 'jxl', 'tiff', 'avif'].includes(target) && (
                    <>
                      <label>{t.metadataMode}</label>
                      <Dropdown
                        label={t.metadataMode}
                        value={options.metadata ?? 'keep'}
                        onChange={(v) => opt('metadata', v as Options['metadata'])}
                        items={[
                          { value: 'keep', label: t.metadataKeep },
                          { value: 'strip', label: t.metadataStrip },
                        ]}
                      />
                      <small>{t.metadataLimits}</small>
                    </>
                  )}
                <label>{t.conflict}</label>
                <Dropdown
                  label={t.conflict}
                  value={conflict}
                  onChange={(v) => setConflict(v as Request['conflict'])}
                  items={[
                    { value: 'rename', label: t.rename },
                    { value: 'skip', label: t.skip },
                    { value: 'overwrite', label: t.overwrite },
                  ]}
                />
              </Collapsible.Content>
            </Collapsible.Root>
            <div className="notice">
              <ShieldCheck size={17} />
              <span>{t.losslessNotice}</span>
            </div>
            {paged &&
              parsePdfPages(options.pdf?.page_text ?? options.pdf?.pages.join(',') ?? '') ===
                null && <p role="alert">{t.pdfPages}</p>}
            <button
              className="button primary full"
              onClick={() => void submit()}
              disabled={
                busy ||
                adding ||
                !files.length ||
                !targets.includes(target) ||
                !!mediaPlan.error ||
                (paged &&
                  parsePdfPages(options.pdf?.page_text ?? options.pdf?.pages.join(',') ?? '') ===
                    null)
              }
            >
              {adding ? <LoaderCircle className="spin" size={17} /> : <ArrowRightLeft size={17} />}
              {adding ? t.working : t.queue}
            </button>
          </div>
        </aside>
      </div>
      {canAnalyze && previewInput && <CompressionAnalysis path={previewInput} fail={w.fail} />}
    </>
  );
}
