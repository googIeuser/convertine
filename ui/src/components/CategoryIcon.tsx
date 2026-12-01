import { DraftingCompass, FileImage, FileText, FileAudio, Film, FolderArchive } from 'lucide-react';
import { isMedia, isVideo } from '../lib/media';
import { isCad, type Format } from '../model';
export default function CategoryIcon({ format, size = 21 }: { format: Format; size?: number }) {
  if (isCad(format)) return <DraftingCompass size={size} />;
  const Icon = ['zip', 'sevenz', 'tar', 'tgz', 'txz', 'gz', 'extract', 'folder', 'frames'].includes(
    format,
  )
    ? FolderArchive
    : [
          'docx',
          'doc',
          'odt',
          'rtf',
          'pptx',
          'markdown',
          'html',
          'pdf',
          'txt',
          'csv',
          'tsv',
          'json',
          'yaml',
          'toml',
          'xml',
          'xlsx',
        ].includes(format)
      ? FileText
      : isVideo(format)
        ? Film
        : isMedia(format)
          ? FileAudio
          : FileImage;
  return <Icon size={size} />;
}
