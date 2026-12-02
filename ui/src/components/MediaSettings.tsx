import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { tr as t } from '../i18n';
import {
  isVideo,
  type MediaInfo,
  type MediaOptions,
  type MediaPlan,
  type MediaCatalog,
} from '../lib/media';
import type { Format } from '../model';
import Dropdown from './Dropdown';
export function useMediaPlan(
  info: MediaInfo | null | undefined,
  to: Format,
  options: MediaOptions,
) {
  const [plan, setPlan] = useState<MediaPlan | null>(null),
    [error, setError] = useState('');
  const key = JSON.stringify(options);
  useEffect(() => {
    if (!info) {
      setPlan(null);
      setError('');
      return;
    }
    let disposed = false;
    const timer = setTimeout(() => {
      void invoke<MediaPlan>('media_plan', { info, to, options })
        .then((p) => {
          if (!disposed) {
            setPlan(p);
            setError('');
          }
        })
        .catch((e) => {
          if (!disposed) {
            setPlan(null);
            setError(String(e));
          }
        });
    }, 180);
    return () => {
      disposed = true;
      clearTimeout(timer);
    };
  }, [info, to, key]);
  return { plan, error };
}
type NumberKey =
  | 'crf'
  | 'bitrate_kbps'
  | 'fps'
  | 'frames_fps'
  | 'width'
  | 'height'
  | 'audio_bitrate_kbps'
  | 'sample_rate'
  | 'channels';
// Backend fields that are not Option<_>: an empty input keeps the last value.
const REQUIRED = new Set<NumberKey>(['crf', 'audio_bitrate_kbps', 'frames_fps']);
// Backend f64 fields; every other numeric field is an unsigned integer.
const FRACTIONAL = new Set<NumberKey>(['fps', 'frames_fps']);
/** Parses typed text: undefined means "not a usable value yet". */
export function parseMediaNumber(
  raw: string,
  integer: boolean,
  optional: boolean,
): number | null | undefined {
  if (raw.trim() === '') return optional ? null : undefined;
  const n = Number(raw);
  if (!Number.isFinite(n)) return undefined;
  return integer ? Math.round(n) : n;
}
export function MediaNumber({
  label,
  value,
  min,
  max,
  integer,
  optional,
  onChange,
}: {
  label: string;
  value: number | null;
  min: number;
  max: number;
  integer: boolean;
  optional: boolean;
  onChange: (value: number | null) => void;
}) {
  const [text, setText] = useState(value == null ? '' : String(value));
  // Follow external changes (presets, reset) without clobbering an equivalent draft.
  useEffect(() => {
    setText((current) =>
      parseMediaNumber(current, integer, optional) === value
        ? current
        : value == null
          ? ''
          : String(value),
    );
  }, [value, integer, optional]);
  const commit = () => {
    const parsed = parseMediaNumber(text, integer, optional);
    const next =
      parsed === undefined ? value : parsed === null ? null : Math.min(max, Math.max(min, parsed));
    setText(next == null ? '' : String(next));
    if (next !== value) onChange(next);
  };
  return (
    <label className="media-option">
      {label}
      <input
        className="number-input"
        type="number"
        min={min}
        max={max}
        step={integer ? 1 : 'any'}
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          const parsed = parseMediaNumber(e.target.value, integer, optional);
          if (
            parsed !== undefined &&
            parsed !== value &&
            (parsed === null || (parsed >= min && parsed <= max))
          ) {
            onChange(parsed);
          }
        }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === 'Enter') commit();
        }}
      />
    </label>
  );
}
export default function MediaSettings({
  hardware = false,
  info,
  target,
  options,
  set,
  plan,
}: {
  hardware?: boolean;
  info: MediaInfo;
  target: Format;
  options: MediaOptions;
  set: (value: MediaOptions) => void;
  plan: MediaPlan | null;
}) {
  const [catalog, setCatalog] = useState<MediaCatalog | null>(null);
  useEffect(() => {
    let active = true;
    void invoke<MediaCatalog>('media_catalog')
      .then((c) => {
        if (active) setCatalog(c);
      })
      .catch(() => {
        if (active) setCatalog(null);
      });
    return () => {
      active = false;
    };
  }, []);
  const opt = <K extends keyof MediaOptions>(key: K, value: MediaOptions[K]) =>
    set({ ...options, [key]: value });
  const number = (key: NumberKey, label: string, min: number, max: number) => (
    <MediaNumber
      key={key}
      label={label}
      value={options[key]}
      min={min}
      max={max}
      integer={!FRACTIONAL.has(key)}
      optional={!REQUIRED.has(key)}
      onChange={(v) => set({ ...options, [key]: v })}
    />
  );
  const videos = (catalog?.encoders ?? []).filter(
    (c) =>
      [
        'libx264',
        'libx265',
        'libaom-av1',
        'libsvtav1',
        'libvpx-vp9',
        'mpeg4',
        'wmv2',
        'flv',
        'mpeg2video',
      ].includes(c) ||
      (hardware && catalog?.hardware[c]),
  );
  const audio = (catalog?.encoders ?? []).filter((c) =>
    [
      'aac',
      'libmp3lame',
      'libvorbis',
      'libopus',
      'flac',
      'alac',
      'pcm_s16le',
      'pcm_s16be',
      'wmav2',
      'mp2',
    ].includes(c),
  );
  return (
    <div className="media-settings">
      <label>{t.mediaMode}</label>
      <Dropdown
        label={t.mediaMode}
        value={options.mode}
        onChange={(v) => opt('mode', v as MediaOptions['mode'])}
        items={[
          { value: 'auto', label: t.mediaAuto },
          { value: 'remux', label: t.mediaRemux },
          { value: 'transcode', label: t.mediaTranscode },
        ]}
      />
      {isVideo(target) && target !== 'gif' && (
        <>
          <label>{t.videoCodec}</label>
          <Dropdown
            label={t.videoCodec}
            value={options.video_codec}
            onChange={(v) => opt('video_codec', v)}
            items={[
              { value: 'auto', label: t.mediaAuto },
              ...videos.map((c) => ({ value: c, label: c })),
            ]}
          />
          {['libx264', 'libx265', 'libaom-av1', 'libsvtav1', 'libvpx-vp9'].includes(
            plan?.video_codec ?? options.video_codec,
          ) &&
            number(
              'crf',
              t.crf,
              0,
              options.video_codec === 'libx264' || options.video_codec === 'libx265' ? 51 : 63,
            )}
          {['mpeg4', 'wmv2', 'flv', 'mpeg2video'].includes(
            plan?.video_codec ?? options.video_codec,
          ) && number('crf', t.videoLegacyQuality, 0, 63)}
          {number('bitrate_kbps', t.videoBitrate, 16, 1000000)}
        </>
      )}
      {(isVideo(target) || target === 'frames') && (
        <>
          {number('width', t.videoWidth, 2, 16384)}
          {number('height', t.videoHeight, 2, 16384)}
          {target === 'frames'
            ? number('frames_fps', t.frameFps, 0.01, 120)
            : number('fps', t.videoFps, 0.1, 240)}
          {target === 'frames' && (
            <label className="checkbox">
              <input
                type="checkbox"
                checked={options.frames_jpeg}
                onChange={(e) => opt('frames_jpeg', e.target.checked)}
              />
              {t.framesJpeg}
            </label>
          )}
        </>
      )}
      {target !== 'gif' &&
        target !== 'frames' &&
        info.streams.some((s) => s.codec_type === 'audio') && (
          <>
            <label>{t.audioStream}</label>
            <Dropdown
              label={t.audioStream}
              value={options.audio_stream === null ? 'auto' : String(options.audio_stream)}
              onChange={(v) => opt('audio_stream', v === 'auto' ? null : Number(v))}
              items={[
                { value: 'auto', label: t.mediaAuto },
                ...info.streams
                  .filter((s) => s.codec_type === 'audio')
                  .map((s) => ({ value: String(s.index), label: `${s.index} · ${s.codec_name}` })),
              ]}
            />
            <label>{t.audioCodec}</label>
            <Dropdown
              label={t.audioCodec}
              value={options.audio_codec}
              onChange={(v) => opt('audio_codec', v)}
              items={[
                { value: 'auto', label: t.mediaAuto },
                ...audio.map((c) => ({ value: c, label: c })),
              ]}
            />
            {!['wav', 'flac', 'alac', 'aiff'].includes(target) &&
              number('audio_bitrate_kbps', t.audioBitrate, 8, 1536)}
            {number('sample_rate', t.sampleRate, 8000, 192000)}
            {number('channels', t.audioChannels, 1, 8)}
            <label className="checkbox">
              <input
                type="checkbox"
                checked={options.loudness}
                onChange={(e) => opt('loudness', e.target.checked)}
              />
              {t.loudness}
            </label>
          </>
        )}
      <label className="checkbox">
        <input
          type="checkbox"
          checked={options.metadata_keep}
          onChange={(e) => opt('metadata_keep', e.target.checked)}
        />
        {t.keepMetadata}
      </label>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={options.subtitle_copy}
          onChange={(e) => opt('subtitle_copy', e.target.checked)}
        />
        {t.copySubtitles}
      </label>
      <small>{t.lossyToLossless}</small>
    </div>
  );
}
