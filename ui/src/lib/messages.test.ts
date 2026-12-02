import { expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { localizeMessage } from './messages';
it('translates technical details and interpolated limits without changing paths', () => {
  setLanguage('en');
  expect(localizeMessage('Invalid option: quality must be between 1 and 100')).toBe(
    'Invalid option: quality must be between 1 and 100',
  );
  setLanguage('tr');
  expect(localizeMessage('Input/output error: Insufficient free disk space')).toBe(
    'Girdi/çıktı hatası: Yetersiz boş disk alanı',
  );
  expect(localizeMessage('jobs must be 1–4')).toBe('jobs 1–4 olmalı');
  expect(localizeMessage('C:/photo.png: Unrecognized file contents')).toBe(
    'C:/photo.png: Dosya içeriği tanınmadı',
  );
  expect(localizeMessage('Unknown engine error')).toBe('Unknown engine error');
  expect(localizeMessage('Transcode; streams/duration/codec verified. first second third')).toBe(
    'Transcode; akış/süre/codec doğrulandı. first second third',
  );
  expect(localizeMessage('C:/Cancelled/Width.png: Unrecognized file contents')).toBe(
    'C:/Cancelled/Width.png: Dosya içeriği tanınmadı',
  );
  expect(localizeMessage('Profile missing: Width')).toBe('Profil bulunamadı: Width');
  expect(localizeMessage('Profile missing: Width Encoding: UTF-8; delimiter: ,.')).toBe(
    'Profil bulunamadı: Width Encoding: UTF-8; delimiter: ,.',
  );
  expect(localizeMessage('Unknown: Cancelled by Width')).toBe('Unknown: Cancelled by Width');
  expect(localizeMessage('C:\\Cancelled\\Width.png: No output')).toBe(
    'C:\\Cancelled\\Width.png: Çıktı yok',
  );
  expect(localizeMessage(String.raw`\\server\Width\a.png: No output`)).toBe(
    String.raw`\\server\Width\a.png: Çıktı yok`,
  );
  expect(localizeMessage('Profile missing: No output')).toBe('Profil bulunamadı: No output');
  expect(
    localizeMessage('Input exceeds resource limit: Header inspection budget exceeded (1 MiB)'),
  ).toBe('Girdi kaynak sınırını aşıyor: Başlık inceleme bütçesi aşıldı (1 MiB)');
  expect(localizeMessage(null)).toBe('');
  setLanguage('en');
});

it('translates multiline error envelopes while preserving opaque interpolated details', () => {
  setLanguage('tr');
  expect(localizeMessage('Invalid option: Profile missing: Width\nHeight')).toBe(
    'Geçersiz ayar: Profil bulunamadı: Width\nHeight',
  );
  setLanguage('en');
});

it('translates nested result notices, watch skips and engine prose while preserving names', () => {
  setLanguage('tr');
  expect(localizeMessage('skip: known output version')).toBe('atlandı: bilinen çıktı sürümü');
  expect(localizeMessage('skip: outside watched root')).toBe('atlandı: izlenen klasörün dışında');
  expect(
    localizeMessage(
      'Output parsed and verified.  Encoding: UTF-8; delimiter: ,. Lossless conversion does not always make a file smaller.',
    ),
  ).toBe(
    'Çıktı ayrıştırıldı ve doğrulandı.  Kodlama: UTF-8; ayırıcı: ,. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  expect(
    localizeMessage(
      'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. Links/special files skipped: Skipped link/special entry: Width. Lossless conversion does not always make a file smaller.',
    ),
  ).toBe(
    'Arşiv yeniden açıldı; yeniden paketlemede içerik SHA-256 ile doğrulandı. Zaman damgaları ve izinler korunmaz. Atlanan bağlantılar/özel dosyalar: Atlanan bağlantı/özel öğe: Width. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  expect(
    localizeMessage(
      'Archive reopened; SHA-256 content verified on repack. Timestamps/modes are not preserved. Lossless conversion does not always make a file smaller.',
    ),
  ).toBe(
    'Arşiv yeniden açıldı. Yeniden paketlenen içerik SHA-256 ile doğrulandı. Zaman damgaları ve izinler korunmaz. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  expect(localizeMessage('GPL-3.0-or-later (external process; not bundled)')).toBe(
    'GPL-3.0-or-later (ayrı işlem; uygulamaya dahil değil)',
  );
  expect(
    localizeMessage(
      'Explorer menu update failed: Invalid option: Settings folders must be absolute',
    ),
  ).toBe('Explorer menüsü güncellenemedi: Geçersiz ayar: Ayar klasörlerinin yolları mutlak olmalı');
  setLanguage('en');
});

it('translates complete interpolated data and media results without changing their values', () => {
  setLanguage('tr');
  expect(
    localizeMessage(
      'Output parsed and verified. Decimal numbers were rewritten as double-precision floats (1.50 → 1.5). Numeric values were verified equal. Lossless conversion does not always make a file smaller.',
    ),
  ).toBe(
    'Çıktı ayrıştırıldı ve doğrulandı. Ondalık sayılar çift duyarlıklı biçimde yeniden yazıldı (1.50 → 1.5). Sayısal değerlerin eşit olduğu doğrulandı. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  expect(
    localizeMessage(
      'Output parsed and verified. CSV stores strings; missing/null become empty, nested strategies change structure; types are not recoverable. Lossless conversion does not always make a file smaller.',
    ),
  ).toBe(
    'Çıktı ayrıştırıldı ve doğrulandı. CSV metin saklar; eksik/null değerler boş olur, iç içe veri ayarları yapıyı değiştirir; türler geri alınamaz. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  const media = localizeMessage(
    'Transcode; streams/duration/codec verified. Dropped streams: [1, 2]; not lossless because not all streams are preserved. Lossy-to-lossless conversion does not recover lost information. Lossless conversion does not always make a file smaller.',
  );
  expect(media).toBe(
    'Transcode; akış/süre/codec doğrulandı. Kopyalanmayan akışlar: [1, 2]; tüm akışlar korunmadığı için kayıpsız sayılmaz. Kayıplı→kayıpsız dönüşüm kayıp bilgiyi geri getirmez. Kayıpsız dönüşüm her zaman daha küçük dosya üretmez.',
  );
  setLanguage('en');
});
