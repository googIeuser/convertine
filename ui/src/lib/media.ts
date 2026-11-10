import type { Format } from '../model';
export const mediaFormats = [
  'mp4',
  'mov',
  'mkv',
  'avi',
  'webm',
  'wmv',
  'flv',
  'mpeg',
  'ts',
  'gif',
  'mp3',
  'wav',
  'flac',
  'aac',
  'm4a',
  'alac',
  'ogg',
  'opus',
  'aiff',
  'wma',
  'frames',
];
export const videoFormats = ['mp4', 'mov', 'mkv', 'avi', 'webm', 'wmv', 'flv', 'mpeg', 'ts', 'gif'];
export const isMedia = (f: Format) => mediaFormats.includes(f);
export const isVideo = (f: Format) => videoFormats.includes(f);
export type MediaStream = {
  index: number;
  codec_type: string | null;
  codec_name: string | null;
  width: number | null;
  height: number | null;
  avg_frame_rate: string | null;
  bit_rate: string | null;
  sample_rate: string | null;
  channels: number | null;
};
export type MediaInfo = {
  streams: MediaStream[];
  format: { format_name: string | null; duration: string | null; bit_rate: string | null };
};
export type MediaOptions = {
  mode: 'auto' | 'remux' | 'transcode';
  video_codec: string;
  crf: number;
  bitrate_kbps: number | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  audio_codec: string;
  audio_bitrate_kbps: number;
  sample_rate: number | null;
  channels: number | null;
  audio_stream: number | null;
  subtitle_copy: boolean;
  metadata_keep: boolean;
  loudness: boolean;
  frames_fps: number;
  frames_jpeg: boolean;
};
export const mediaDefaults: MediaOptions = {
  mode: 'auto',
  video_codec: 'auto',
  crf: 23,
  bitrate_kbps: null,
  width: null,
  height: null,
  fps: null,
  audio_codec: 'auto',
  audio_bitrate_kbps: 192,
  sample_rate: null,
  channels: null,
  audio_stream: null,
  subtitle_copy: true,
  metadata_keep: true,
  loudness: false,
  frames_fps: 1,
  frames_jpeg: false,
};
export type MediaCatalog = {
  encoders: string[];
  muxers: string[];
  hardware: Record<string, boolean>;
};
export type MediaPlan = {
  mode: 'remux' | 'transcode';
  video_codec: string;
  audio_codec: string;
  notice: string;
};
