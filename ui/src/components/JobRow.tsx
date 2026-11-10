import { localizeMessage } from '../lib/messages';
import CategoryIcon from './CategoryIcon';
import { isMedia } from '../lib/media';
import { invoke } from '@tauri-apps/api/core';
import {
  ArrowUpRight,
  Check,
  FolderOpen,
  LoaderCircle,
  Pause,
  Play,
  RotateCcw,
  X,
} from 'lucide-react';
import { tr as t } from '../i18n';
import { pretty } from '../lib/format';
import { name, type JobSummary } from '../model';
export default function JobRow({
  job: j,
  action,
  fail,
}: {
  job: JobSummary;
  action: (id: number, action: string) => Promise<void>;
  fail: (e: unknown) => void;
}) {
  return (
    <div className="job-row">
      <span className={`file-icon ${j.state === 'done' ? 'success' : ''}`}>
        {j.state === 'running' ? (
          <LoaderCircle className="spin" size={20} />
        ) : j.state === 'done' ? (
          <Check size={20} />
        ) : (
          <CategoryIcon format={j.to} size={20} />
        )}
      </span>
      <div className="job-info">
        <strong title={j.first_input}>
          {name(j.first_input)}
          {j.input_count > 1 ? ` +${j.input_count - 1}` : ''}
          <span className="format-tag">{j.to.toUpperCase()}</span>
        </strong>
        {(j.error || j.output) && (
          <small className={j.error ? 'error-text' : ''}>
            {(j.error ? localizeMessage(j.error) : null) ??
              `${pretty(j.input_bytes ?? 0)} → ${pretty(j.output_bytes ?? 0)} · ${j.skipped ? t.skipped : localizeMessage(j.message)}`}
          </small>
        )}
        {j.state === 'running' && (
          <div
            className="progress-track"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={isMedia(j.to) ? j.progress : undefined}
          >
            {isMedia(j.to) ? (
              <div className="progress-fill" style={{ width: `${j.progress}%` }} />
            ) : (
              <div className="progress-indeterminate" />
            )}
          </div>
        )}
      </div>
      <span className={'state state-' + j.state}>
        {t.states[j.state]}
        {j.state === 'running' && isMedia(j.to) ? ` ${j.progress}%` : ''}
      </span>
      <div className="row-actions">
        {j.state === 'queued' && (
          <button
            className="icon-button"
            title={t.pause}
            aria-label={t.pause}
            onClick={() => void action(j.id, 'pause')}
          >
            <Pause size={16} />
          </button>
        )}
        {j.state === 'paused' && (
          <button
            className="icon-button"
            title={t.resume}
            aria-label={t.resume}
            onClick={() => void action(j.id, 'resume')}
          >
            <Play size={16} />
          </button>
        )}
        {['queued', 'running', 'paused'].includes(j.state) && (
          <button
            className="icon-button"
            title={t.cancel}
            aria-label={t.cancel}
            onClick={() => void action(j.id, 'cancel')}
          >
            <X size={16} />
          </button>
        )}
        {['failed', 'cancelled'].includes(j.state) && (
          <button
            className="icon-button"
            title={t.retry}
            aria-label={t.retry}
            onClick={() => void action(j.id, 'retry')}
          >
            <RotateCcw size={16} />
          </button>
        )}
        {j.output && (
          <>
            <button
              className="icon-button"
              title={t.open}
              aria-label={t.open}
              onClick={() => void invoke('open_output', { id: j.id, reveal: false }).catch(fail)}
            >
              <ArrowUpRight size={17} />
            </button>
            <button
              className="icon-button"
              title={t.reveal}
              aria-label={t.reveal}
              onClick={() => void invoke('open_output', { id: j.id, reveal: true }).catch(fail)}
            >
              <FolderOpen size={16} />
            </button>
          </>
        )}
      </div>
    </div>
  );
}
