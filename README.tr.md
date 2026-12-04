<img src="assets/logo.svg" width="56" height="56" alt="Convertine">

# Convertine

[English](README.md) | **Türkçe**

Convertine, Windows 10 ve 11 için bir dosya dönüştürücüdür. Görselleri, PDF'leri, video ve sesleri, arşivleri, veri dosyalarını ve belgeleri tek tek ya da bütün bir klasör olarak dönüştürür.

![Convertine ana ekranı](docs/images/home.png)

## İndirme

Kurulum dosyasını veya portable ZIP'i [Releases](https://github.com/googIeuser/convertine/releases) sayfasından indirin.

- **Kurulum** (`Convertine_<sürüm>_x64-setup.exe`): Geçerli kullanıcı için kurulur ve Gezgin'in sağ tık menüsüne eklenebilir. Eksik WebView2 ve Visual C++ bileşenlerini kurar; motorlar için seçim yapmanız gerekmez. İnternet bağlantısı gerekir ve Windows bu bileşenler için yönetici izni isteyebilir.
- **Portable** (`Convertine_<sürüm>_windows-x64-portable.zip`): ZIP'in tamamını yazılabilir bir klasöre çıkarın ve `convertine.exe` dosyasını çalıştırın. Ayarlar ve geçmiş yanındaki `data` klasöründe tutulur.

İkisi için de [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) (Windows 11'de zaten var) ve [Microsoft Visual C++ x64 Redistributable](https://learn.microsoft.com/tr-tr/cpp/windows/latest-supported-vc-redist?view=msvc-170) gerekir.

Paketler henüz kod imzalı değil, bu yüzden ilk çalıştırmada Windows SmartScreen uyarı gösterebilir.

## Neleri dönüştürür

| Tür | Biçimler |
|---|---|
| Görseller | PNG, JPEG, WebP, JPEG XL, TIFF; birden çok görseli tek PDF'te birleştirme |
| Fotoğrafçılık | RAW (DNG, CR2, CR3, NEF, ARW, RAF ve diğerleri), birleştirilmiş PSD görüntüsü, HEIC/HEIF, AVIF, BMP ve TGA. Dosyaya göre JPEG, PNG, TIFF, WebP, AVIF veya BMP çıktısı. |
| CAD | DWG → PDF/DXF ve DXF → PDF. 2B paftaları ya da model alanını yatay A4'e sığdırır. Harici referanslar, baskı stilleri ve 3B görünüm kapsam dışıdır. |
| PDF | Birleştirme, bölme, sayfa seçme ve sıralama, döndürme; sayfaları PNG, JPEG veya TIFF'e çevirme ve metin çıkarma (PDFium gerekir) |
| Video | MP4, MOV, MKV, AVI, WebM, WMV, FLV, MPEG, TS, GIF; video karelerini görsel olarak kaydetme (FFmpeg gerekir) |
| Ses | MP3, WAV, FLAC, AAC, M4A, ALAC, OGG, Opus, AIFF, WMA; videodan ses çıkarma (FFmpeg gerekir) |
| Arşivler | ZIP, 7Z, TAR, TAR.GZ, TAR.XZ, GZIP; klasörü paketleme veya arşivi çıkarma |
| Veri | CSV, TSV, JSON, YAML, TOML, XLSX; XML'den JSON'a |
| Belgeler | TXT'den PDF'e dahili; DOCX, ODT, RTF, PPTX, HTML ve Markdown için LibreOffice veya Pandoc gerekir |

Her çıktı dönüşümden sonra açılıp kontrol edilir; kontrolden geçmeyen dosya kaydedilmez. Kaynak dosyalar hiçbir zaman değiştirilmez. Kayıpsız dönüşüm dosyayı büyütebilir; önceki ve sonraki gerçek boyutlar gösterilir.

Yeni fotoğraf dönüşümleri tek bir 8 bit görüntü üretir. RAW, kamera beyaz dengesiyle sRGB'ye dönüştürülür ve kamera üst verileri aktarılmaz. Hareketli görseller, HDR çıktısı, şifreli PDF ve arşivler ile OCR desteklenmez.

## Özellikler

- Duraklatma, iptal ve yeniden deneme olan kuyruk; her dosya için ilerleme
- Dosya boyutlarıyla önce/sonra önizleme
- Son dönüşümünüzü ve en sık kullandığınız dönüşümleri gösteren ana ekran
- Hedef biçimi ve ayarlarını tekrar kullanmak için kaydeden profiller
- Convertine açıkken izlenen klasöre gelen yeni dosyaları dönüştüren klasör otomasyonları
- Gezgin menüsü: dosyaları seçin, sağ tıklayın ve **Convertine ile dönüştür**'ü seçin (Windows 11'de **Diğer seçenekleri göster** altında)
- Ana pencereyi açmadan dönüştürmek için hızlı panel
- İngilizce ve Türkçe arayüz, açık ve koyu tema
- Komut satırı aracı: `cli/convertine.exe`
- Uygulama açıkken otomatik sürüm kontrolü. İmza desteğiyle kurulan sürümde, kuyruk boş ve klasör otomasyonları duraklatılmışken **Ayarlar** üzerinden yeni sürüm indirilebilir. Portable sürüm GitHub sürüm sayfasını açar.

## Ek motorlar

Convertine eksik motorların hepsini ilk açılışta kendisi indirir; kurulum ve portable sürümde aynıdır. Motorlar geçerli kullanıcının motor klasörüne kurulur, bu yüzden yönetici izni gerekmez. İlerleme pencerenin üstündeki bantta görünür ve bu sırada dönüştürmeye devam edebilirsiniz. Bir motor indirilemezse (örneğin internet yoksa) bant yeniden deneme sunar, bir sonraki açılışta da tekrar denenir. İndirmeler sabit bir sürüme bağlıdır ve kurulmadan önce SHA-256 ile doğrulanır. **Ayarlar → Motorlar** her motoru lisansıyla birlikte listeler. Sessiz kurulumda motorları ilk açılıştan önce hazırlamak için `/S /ENGINES` kullanılabilir.

| Motor | Ne için | İndirme |
|---|---|---|
| FFmpeg | Video ve ses | yaklaşık 100 MB |
| PDFium | PDF ve belge sayfalarını görsele çevirme, PDF metni | yaklaşık 4 MB |
| LibreOffice | Office belgeleri (DOCX, PPTX, XLSX, ODT ve diğerleri) | yaklaşık 375 MB; resmî MSI bu kullanıcı için açılır |
| Pandoc | Markdown, HTML, DOCX | yaklaşık 45 MB |
| LibreDWG | DWG çiziminden PDF/DXF | yaklaşık 13 MB |
| HEIC çözücü | HEIC ve HEIF fotoğraflarını okuma | yaklaşık 7 MB |

## Komut satırı

```powershell
convertine convert photo.png --to webp --quality 85
convertine convert camera.CR2 --to tiff
convertine convert drawing.dwg --to pdf
convertine convert video.mkv --to mp4
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine batch photos --to jpeg --recursive --output converted
convertine engines list
```

Bütün seçenekler için `convertine --help` komutunu çalıştırın. CLI başvurusunun tamamı [docs/TECHNICAL.tr.md](docs/TECHNICAL.tr.md) dosyasında.

## Kaynaktan derleme

Gerekenler: Rust (stable, MSVC), Visual Studio 2022 C++ Build Tools, Windows SDK, CMake, pip ile x64 Python 3.13, npm ile Node.js ve cargo-tauri 2.13 veya sonrası. Paket kontrolü için 7-Zip uyumlu bir komut satırı aracı da gerekir.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libjxl.ps1
cd ui
npm install
cd ..
powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1
powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1 -SkipBuild
```

Kurulum dosyası `target/x86_64-pc-windows-msvc/release/bundle/nsis/`, portable ZIP ise `target/portable/` klasörüne yazılır. Testler:

```powershell
cargo test --workspace
cd ui
npm test
```

Derleme ayrıntıları, doğrulanmış sınırlar ve sorun giderme: [docs/TECHNICAL.tr.md](docs/TECHNICAL.tr.md).

### İmzalı güncellemeler

`cargo tauri signer generate -w <depo-dışındaki-yol>` ile bir anahtar çifti oluşturup yedekleyin. GitHub Actions'ta `CONVERTINE_UPDATER_PUBLIC_KEY` değişkenini ve `TAURI_SIGNING_PRIVATE_KEY` ile `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` sırlarını ayarlayın. `main` dalında **Windows release** akışı, kurulum dosyasını, sürüme bağlı imzayı, `latest.json` dosyasını ve portable ZIP'i bir sürüm taslağına ekler. Taslak yayımlandığında aynı anahtara güvenen kurulumlar güncellenebilir. v0.1.0 kullanıcılarının ilk imzalı sürümü elle kurması gerekir.

## Lisans

Convertine [MIT](LICENSE-MIT) VEYA [Apache-2.0](LICENSE-APACHE) lisanslıdır. Üçüncü taraf lisansları [THIRD_PARTY.md](THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](DEPENDENCY_LICENSES.md) ve `LICENSES/` içinde listelenir. FFmpeg ve Pandoc GPL programlarıdır; Convertine bunları hiçbir zaman pakete eklemez ve yalnızca ayrı işlem olarak çalıştırır.
