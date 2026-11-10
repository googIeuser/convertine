<img src="assets/logo.svg" width="56" height="56" alt="Convertine">

# Convertine

[English](README.md) | **Türkçe**

Convertine, Windows 10 ve 11 için bir dosya dönüştürücüdür. Görselleri, PDF'leri, video ve sesleri, arşivleri, veri dosyalarını ve belgeleri tek tek ya da bütün bir klasör olarak dönüştürür.

![Convertine ana ekranı](docs/images/home.png)

## İndirme

Kurulum dosyasını veya portable ZIP'i [Releases](https://github.com/googIeuser/convertine/releases) sayfasından indirin.

- **Kurulum** (`Convertine_<sürüm>_x64-setup.exe`): Yalnızca geçerli kullanıcı için kurulur, yönetici izni gerekmez. Kurulum sırasında Convertine'i Gezgin'in sağ tık menüsüne ekleyebilir ve masaüstü kısayolu oluşturabilirsiniz.
- **Portable** (`Convertine_<sürüm>_windows-x64-portable.zip`): ZIP'in tamamını yazılabilir bir klasöre çıkarın ve `convertine.exe` dosyasını çalıştırın. Ayarlar ve geçmiş yanındaki `data` klasöründe tutulur.

İkisi için de [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) (Windows 11'de zaten var) ve [Microsoft Visual C++ x64 Redistributable](https://learn.microsoft.com/tr-tr/cpp/windows/latest-supported-vc-redist?view=msvc-170) gerekir.

Paketler henüz kod imzalı değil, bu yüzden ilk çalıştırmada Windows SmartScreen uyarı gösterebilir.

## Neleri dönüştürür

| Tür | Biçimler |
|---|---|
| Görseller | PNG, JPEG, WebP, JPEG XL, TIFF; birden çok görseli tek PDF'te birleştirme |
| PDF | Birleştirme, bölme, sayfa seçme ve sıralama, döndürme; sayfaları PNG, JPEG veya TIFF'e çevirme ve metin çıkarma (PDFium gerekir) |
| Video | MP4, MOV, MKV, AVI, WebM, WMV, FLV, MPEG, TS, GIF; video karelerini görsel olarak kaydetme (FFmpeg gerekir) |
| Ses | MP3, WAV, FLAC, AAC, M4A, ALAC, OGG, Opus, AIFF, WMA; videodan ses çıkarma (FFmpeg gerekir) |
| Arşivler | ZIP, 7Z, TAR, TAR.GZ, TAR.XZ, GZIP; klasörü paketleme veya arşivi çıkarma |
| Veri | CSV, TSV, JSON, YAML, TOML, XLSX; XML'den JSON'a |
| Belgeler | TXT'den PDF'e dahili; DOCX, ODT, RTF, PPTX, HTML ve Markdown için LibreOffice veya Pandoc gerekir |

Her çıktı dönüşümden sonra açılıp kontrol edilir; kontrolden geçmeyen dosya kaydedilmez. Kaynak dosyalar hiçbir zaman değiştirilmez. Kayıpsız dönüşüm dosyayı büyütebilir; önceki ve sonraki gerçek boyutlar gösterilir.

Desteklenmeyenler: AVIF çıktısı, hareketli veya HDR görseller, şifreli PDF ve arşivler, OCR.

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

## Ek motorlar

Bazı dönüşümler Convertine'e dahil olmayan ayrı bir program kullanır. Convertine bilgisayarınızda zaten kurulu olanları bulur. FFmpeg ve PDFium, lisanslarını onayladıktan sonra **Ayarlar → Motorlar** bölümünden de kurulabilir.

| Motor | Ne için | Nasıl edinilir |
|---|---|---|
| FFmpeg | Video ve ses | Ayarlar → Motorlar |
| PDFium | PDF sayfalarını görsele çevirme, PDF metni | Ayarlar → Motorlar |
| LibreOffice | Office belgeleri | [libreoffice.org](https://www.libreoffice.org/download/download-libreoffice/) |
| Pandoc | Markdown, HTML, DOCX | [pandoc.org](https://pandoc.org/installing.html) |

## Komut satırı

```powershell
convertine convert photo.png --to webp --quality 85
convertine convert video.mkv --to mp4
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine batch photos --to jpeg --recursive --output converted
convertine engines list
```

Bütün seçenekler için `convertine --help` komutunu çalıştırın. CLI başvurusunun tamamı [docs/TECHNICAL.tr.md](docs/TECHNICAL.tr.md) dosyasında.

## Kaynaktan derleme

Gerekenler: Rust (stable, MSVC), Visual Studio 2022 C++ Build Tools, Windows SDK, CMake, npm ile Node.js ve cargo-tauri 2.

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

## Lisans

Convertine [MIT](LICENSE-MIT) VEYA [Apache-2.0](LICENSE-APACHE) lisanslıdır. Üçüncü taraf lisansları [THIRD_PARTY.md](THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](DEPENDENCY_LICENSES.md) ve `LICENSES/` içinde listelenir. FFmpeg ve Pandoc GPL programlarıdır; Convertine bunları hiçbir zaman pakete eklemez ve yalnızca ayrı işlem olarak çalıştırır.
