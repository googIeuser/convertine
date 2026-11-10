import { FilePlus2, FolderOpen } from 'lucide-react';
import { tr as t } from '../i18n';

export default function FileActions({
  pick,
  primary = false,
}: {
  pick: (folder?: boolean) => Promise<void>;
  primary?: boolean;
}) {
  return (
    <>
      <button className={primary ? 'button primary' : 'button'} onClick={() => void pick()}>
        <FilePlus2 size={16} />
        {t.files}
      </button>
      <button className="button quiet" onClick={() => void pick(true)}>
        <FolderOpen size={16} />
        {t.folder}
      </button>
    </>
  );
}
