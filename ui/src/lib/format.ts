import { currentLanguage } from '../i18n';
export function pretty(n: number) {
  const size = Math.abs(n);
  const unit = size >= 1073741824 ? 1073741824 : size >= 1048576 ? 1048576 : 1024;
  return (
    new Intl.NumberFormat(currentLanguage() === 'tr' ? 'tr-TR' : 'en-US', {
      maximumFractionDigits: 1,
    }).format(n / unit) + (unit === 1073741824 ? ' GB' : unit === 1048576 ? ' MB' : ' KB')
  );
}
