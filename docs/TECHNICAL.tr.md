# Convertine teknik başvuru

[English](TECHNICAL.md) | **Türkçe**

Derleme ayrıntıları, doğrulanmış sınırlar, CLI başvurusu ve sorun giderme. Kısa tanıtım için [README](../README.tr.md) dosyasına bakın.

## Kurulum ve derleme

Rust MSVC, VS 2022 C++ araçları, Windows SDK, CMake, Node/npm, WebView2 ve cargo-tauri 2 gerekir. Clang/Ninja/NASM gerekmez. libjxl BSD kaynakları MSVC `/O2` ile derlenir; GPL jpegxl-rs bağlanmaz.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libjxl.ps1
cd ui
npm install
npm run build
npx tsc --noEmit
npm test
npm run format:check
cd ..
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python -X utf8 scripts/release_build.py cargo build --release -p convertine-cli
cargo tauri dev --target x86_64-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File scripts/build-desktop.ps1
```

CLI: `target/release/convertine.exe`. Masaüstü: `target/x86_64-pc-windows-msvc/release/convertine.exe`. NSIS: `target/x86_64-pc-windows-msvc/release/bundle/nsis/Convertine_0.1.0_x64-setup.exe`. `scripts/build-desktop.ps1 -DebugBuild -NoBundle` çalışır debug EXE üretir. Ayrı hedef dizini masaüstü EXE'nin CLI'yi ezmesini önler.

## Doğrulananlar ve sınırlar

| Alan | Uygulanan ve doğrulanan | Sınır / henüz uygulanmayan |
|---|---|---|
| Görüntü | PNG/JPEG/WebP/JXL/TIFF; JPEG reconstruction SHA-256, 8/16 bit alfa dahil kayıpsız JXL, kayıplı JXL/WebP; her çıktı yeniden çözülür | Statik görüntü ve tek sayfa TIFF; AVIF kodlama, HDR/CMYK/animasyon yok |
| Görüntü→PDF | Kullanıcı sırasıyla tek çok sayfalı PDF, DPI boyutu; JPEG yeniden kodlanmadan DCT, EXIF yönü sayfa matrisiyle uygulanır | Saydamlık beyaz; PDF içindeki ICC renk yönetimi uygulanmadı |
| Medya | FFprobe bilgileri; remux/transcode ayrımı; MP4/MOV/MKV/AVI/WebM/WMV/FLV/MPEG/TS/GIF; MP3/WAV/FLAC/AAC/M4A/ALAC/OGG/OPUS/AIFF/WMA; ses/kare çıkarma | Yalnız mevcut codec/muxer; donanım kodlayıcıları gerçek tek kare testi geçerse sunulur; HDR ton eşleme yok |
| Medya doğrulama | Çıktı akış/codec/boyut/süre kontrolü; tamsayı kayıpsız seste seçili akış dahil PCM MD5; gerçek ilerleme ve süreç ağacı iptali | Kayıplı→kayıpsız eski bilgiyi geri getirmez. Süre toleransı min(0,3 sn + %0,05, 2 sn); en fazla 10.000 kare |
| PDF araçları | Birleştir, ayır, sayfa seç/sırala/tekrarla, döndür; yeniden açıp sayfa/içerik kontrolü; CLI + arayüz | Belge düzeyi yer imleri, imzalar, formlar ve ekler korunmaz; şifreli PDF, sıkıştırma/OCR yok |
| PDFium | PDF→PNG/JPEG/TIFF sayfa klasörü ve TXT; sayfa aralığı/DPI; geçici gerçek DLL kurulumu ile test | DLL isteğe bağlı, paketlenmez. Yoksa hedefler gizlenir; motor durumu açıklanır. Metin çıkarma OCR değildir |
| Arşiv | Saf Rust ZIP/7Z/TAR/TAR.GZ/TAR.XZ/GZIP, yeniden paketle, klasörü ZIP/7Z yap, atomik çıkart; içerik SHA-256 | Yol kaçışı, sürücü/UNC, aygıt/ADS adları, çakışma ve bombalar reddedilir. Bağlantılar uyarıyla atlanır. Sınırlı PAX path/linkpath destekli; şifreli arşiv yok. GZIP hedefinde yalnız tek dosya; açarken başlıktaki ad veya arşivin kök adı kullanılır |
| Veri | CSV↔JSON, JSON↔YAML, JSON/YAML↔TOML, XML→JSON, CSV↔XLSX, TSV↔CSV | Yalnız doğrudan çiftler. CSV: UTF-8/UTF-16 BOM, Windows-1254/1252 sezgisel algılama; virgül/noktalı virgül/sekme seçimi ve raporlama. CSV metindir; iç içe JSON reddet/düzleştir/JSON hücre. TOML null/nesne dışı kökü reddeder. XML @öznitelik/#text; karma sıra ve yorum kaybı. XLSX seçili sayfa değerleri; formül/biçim kaybı |
| Metin PDF | Gömülü OFL Noto Sans ile Türkçe UTF-8 TXT→PDF; metin geri çıkarılarak doğrulanır | Yazı tipinin glif kapsamı, karmaşık şekillendirme yok; 8 MiB / 1.000 sayfa |
| Dış belge motorları | LibreOffice/Pandoc adaptörleri, argv testleri; ayrı profil/zaman aşımı, makro kapatma ayarı, Pandoc sandbox; yalnız mevcut motorların grafiği | **Geçici LibreOffice 26.2.6/Pandoc 3.13 ile gerçek MD→DOCX, DOCX→PDF/ODT/Markdown, ODT→DOCX, HTML→PDF testleri geçti; uzak görsel sunucusuna sıfır istek.** Motorlar sistemde bırakılmadı; diğer yollar uçtan uca doğrulanmadı. DOC/DOCX/ODT/RTF/PPTX/XLSX/PDF ve Markdown/HTML yolları motor gerektirir; PDF→DOCX düzen garantisi yok |
| Metadata | PNG/JPEG/WebP/JXL piksel yollarında ICC/EXIF koru/temizle; yön normalize edilir ve alanlar kontrol edilir. TIFF ICC | TIFF EXIF ve XMP yok. JPEG reconstruction tüm orijinal baytları korur; temizleme için piksel modu gerekir. JXL zorunlu renk bilgisinden sRGB ICC üretebilir |
| Önizleme | Gerçek görüntü/video/PDF küçük resmi, medya bilgileri, önce/sonra ve kaydırıcı; 128 MiB / 512 dosya LRU | PDF için PDFium; diğer türlerde açık neden. Ses dalga biçimi/kapak yok |
| Arayüz/kuyruk | Türkçe/İngilizce, açık/koyu tema/vurgu, sanallaştırma, akışlı inceleme, SQLite toparlanma/sayfalama, duraklat/iptal/yeniden dene | Kalıcı profiller, isteğe bağlı klasör otomasyonu, klasik HKCU Explorer menüsü ve bağımsız hızlı panel var. Windows 11 modern menüsü yok |
| Dağıtım | Kullanıcı başına NSIS ve masaüstü + CLI portable; gerçek sessiz kurulum, release açılışı, iki sessiz kaldırma, Explorer vazgeçme; sürücüsüz portable WebView profili ve değişmeyen Convertine kayıtları | İmzasız; WebView2 ve Visual C++ v14 x64 gerekir; temiz makine testi yok |
| Kararlılık | Rust/arayüz regresyon testleri; tam GUI ve bağımsız quick smoke; disk dolması seam'i, öldürülen süreç toparlanması, 5,258 GiB / 2.010 dosya CLI ve kuyruk stresi; release hata raporu ZIP'i açılıp sansür denetlendi | Sentetik sıkıştırılabilir veri; gerçek OS bildirimi/oturum başlangıcı ve canlı güncelleme yanıtı uçtan uca doğrulanmadı |

Güncel dağıtım/kararlılık sonuçları: [docs/PHASE4.md](PHASE4.md). Önceki komut çıktıları, motor hashleri ve GUI kayıtları: [Faz 3](PHASE3.md), [Faz 2](PHASE2.md). Ham kayıtlar yalnız yerelde, Git tarafından yok sayılan `.deps/reports/` altındadır; depoya veya paketlere eklenmez.

## CLI kullanımı

```powershell
convertine profiles list
convertine profiles export -o profiles.json
convertine profiles import profiles.json
convertine convert photo.jpg --profile "Fotoğraf Arşivleme"
convertine formats photo.jpg --json
convertine convert photo.jpg --to jxl --jxl-mode reconstruction
convertine convert photo.jpg --to jxl --jxl-mode pixel-lossless --effort 7
convertine convert image.png --to jxl --lossless
convertine convert image.png --to webp --quality 85 --strip-metadata
convertine verify-jxl photo.jpg --json
convertine pdf second.jpg first.png --dpi 96 --output out
convertine convert movie.mov --to mp4 --media-mode remux --output out
convertine convert video.mkv --to mp4 --media-mode transcode --codec h264 --crf 23 --resolution 1280x720 --fps 30
convertine convert sound.wav --to flac
convertine convert video.mp4 --to mp3 --audio-stream 1 --audio-bitrate 192
convertine convert video.mp4 --to frames --frame-interval 2 --frames-jpeg
convertine pdf merge a.pdf b.pdf -o combined.pdf
convertine pdf select combined.pdf --pages 3,1-2 -o selected.pdf
convertine pdf rotate combined.pdf --pages 2 --degrees 90 -o rotated.pdf
convertine pdf split combined.pdf -o pages
convertine convert combined.pdf --to png --pages 1-3 --dpi 144
convertine convert folder --to 7z --output archives
convertine convert input.zip --to 7z --output archives
convertine extract input.zip --output extracted
convertine convert table.csv --to xlsx
convertine convert nested.json --to csv --nested flatten
convertine convert book.xlsx --to csv --sheet Sheet1
convertine convert text.txt --to pdf
convertine batch inputs --to png --recursive --jobs 2 --output outputs
convertine engines list --json
convertine engines info ffmpeg --json
convertine engines install ffmpeg --accept-license
convertine engines install pdfium --accept-license
```

Diğer seçenekler `--help` içindedir. `--json` tüm komutlarda geçerli; hata stderr, başarı stdout'a yazılır. Çıktı kaynak yanındaki `Convertine Output`; varsayılan çakışma `rename`, ayrıca `skip`/`overwrite`. Dolu klasör atomik olarak ezilemediğinden klasör çıktısında overwrite reddedilir. Kaynak hiçbir zaman ezilmez. Batch çıktı klasörlerini ve gizli/sistem dosyalarını taramaz; geçici SQLite kullanır. Desteklenmeyen girdiler sayılarak atlanır; kalan işler başarılıysa çıkış kodu 0, dönüşüm hatası varsa 5 olur. Masaüstü kuyruğu uygulama veri dizinindedir.

| Kod | Anlam |
|---|---|
| 0 | Başarı / istenen atlama |
| 2 | Kullanım / ayar hatası |
| 3 | Desteklenmeyen çift / eksik motor |
| 4 | Bozuk girdi / kaynak sınırı / doğrulama hatası |
| 5 | Kısmi batch hatası |
| 6 | Dosya / disk / SQLite hatası |
| 7 | İptal |

Görüntü bellek bütçesi `CONVERTINE_MEMORY_MIB` ile 16–4096 MiB arasında ayarlanır, varsayılan 1024 MiB; yerel görüntü/PDF girdisi 512 MiB, medya/arşiv 128 GiB, yapısal metin 64 MiB. CSV akışlıdır: kayıt 1 MiB, 16.384 sütun, 10 milyon kayıt. XLSX açılmış XML 256 MiB, çıktı 5 milyon hücre. Arşiv: toplam 8 GiB, kayıt başına 2 GiB, 100 bin kayıt, oran 1000. İşçiler/JXL ortak CPU bütçesi kullanır; varsayılan tek ağır video işi. Motor önce yönetilen dizinde, sonra PATH'te aranır; test/taşınabilir kullanım için `CONVERTINE_ENGINES_DIR` ayarlanabilir.

## Tekrarlanabilir doğrulama

```powershell
python -X utf8 scripts/validate_phase4.py rust ui gui quick bundle portable gate licenses
# Explicit real installer test (see warning below):
python -X utf8 scripts/validate_phase4.py distribution
# Optional real external-engine/performance/stress runs:
python -X utf8 scripts/validate_phase4.py pdfium office perf stress
```

**Kurulum testi uyarısı:** `distribution` gerçek kullanıcı başına kurulum yapar; HKCU Explorer/kaldırma/tercih anahtarlarına yazar. Kurulan EXE’yi açar, saklanan tercihi yeniden kurulumla sınar ve sessizce kaldırır. TEMP uygulama verisi, sahip olunan durum/kısayollar için snapshot/restore kullanır; mevcut kurulum, Convertine anahtarı veya başlangıç tercihi varsa çalışmayı reddeder. Salt okunur test değildir.

PDFium testi yalnız otomatik silinen TEMP dizinine kurar. GUI smoke resmi Tauri WebDriver ve eşleşen Microsoft Edge sürücüsünü kullanır (`scripts/setup-webdriver.ps1`). Dosya seçme test kancası yalnız özel debug smoke derlemesinde vardır; normal sürümde bulunmaz. Testler küçük örnekleri üretir, büyük ikililer depoya eklenmez.

Convertine MIT OR Apache-2.0; yerel codec ve Rust kitaplıkları izinli lisanslıdır. İsteğe bağlı GPL FFmpeg/Pandoc ayrı süreçtir, bağlanmaz/paketlenmez. Filee'den uyarlanan indirme pini MIT atfıyla korunur; arayüz/marka kopyalanmaz. [THIRD_PARTY.md](../THIRD_PARTY.md), [DEPENDENCY_LICENSES.md](../DEPENDENCY_LICENSES.md), `LICENSES/`.

## Profiller, otomasyon ve hızlı dönüşüm

Profiller tür filtresi, hedef/ayarlar, çıktı klasörü, güvenli `{stem}` / `{format}` ad şablonu ve çakışma politikasını kuyruk yanındaki `settings.sqlite` içinde saklar. Yerleşik profiller salt okunurdur; farklı adla kopya kaydedebilirsiniz. Arayüz, Dönüştür ekranındaki mevcut ayarları kaydeder; kullanılabilir profiller/öneriler gerçek dosya türü ve motor kaydına göre belirlenir. AVIF kodlayıcısı yoktur. CLI `--profile` kayıtlı ayarları kullanır; `--output` çıktı klasörünü değiştirebilir. `--to` ile birlikte kullanılmaz; kalite/çaba gibi bayraklar `--to` dönüşümlerine aittir. JSON içe/dışa aktarma yalnız kullanıcı profillerini taşır (1 MiB / 1.000 profil). Taşınabilir/test veritabanı: `CONVERTINE_SETTINGS_DB`.

Klasör kuralları kapalı oluşturulur. Açıkça etkinleştirme mevcut dosyaları da tarar; uygulama açıkken alt klasörleri izler. Profilin açık bir çıktı klasörü olmalı ve izlenen kökten farklı olmalıdır. Boyut/mtime 2 saniye sabit kalmalı, dosya özel erişimle açılabilmelidir. Çıktı klasörleri, bilinen kuyruk çıktıları ve `.convertine-*` dosyaları atlanır. İçerik SHA-256 anahtarı ve iş aynı SQLite işlemiyle yazılır; yeniden başlatma yinelenen iş üretmez. Kuralı kapatma yeni gönderimleri durdurur; mevcut işleri Kuyruk ekranından kontrol edin. Günlük 10.000 olayla sınırlıdır. Başarısız işleri kuyruktan yeniden deneyebilirsiniz. Uygulama kapalıyken çalışan hizmet yoktur.

NSIS kullanıcıya özel klasik dosya menüsünü kaydeder; Ayarlar kaldırıp yeniden ekleyebilir. Windows 11'de **Daha fazla seçenek göster** altında görünür. Filee'nin sparse paket/IExplorerCommand yaklaşımı incelendi; modern menü uygulanmadı. Masaüstü `convertine.exe --quick "C:\klasör\foto.png"` ana pencereyi göstermeden üstte kalan hızlı paneli açar veya dosyaları mevcut örneğe iletir. Panel gerçek hedef/profilleri ve kuyruk ilerlemesini kullanır. Genel kısayol varsayılan kapalıdır; Ayarlar'da değer girip kaydedilebilir, boş değer kapatır.

Sıkıştırma analizi en fazla 512×512, 8 bit örneği gerçek PNG/JPEG/WebP/JXL adaylarına kodlayıp yeniden açar. Örnek bayt boyutu, örnek çözme + kodlama süresi (doğrulama/SSIM hariç) ve hesaplanan global SSIM gösterilir. Tam opak görüntülerde RGB karşılaştırılır; diğerlerinde alfa da katılır. Tam dosya boyutu tahmini, yerel pencereli SSIM veya algısal renk doğruluğu iddiası yoktur; JPEG alfa düzleştirmesi puana yansır.

Motor Job Object varsayılanı toplam 4 GiB bellek / 16 etkin süreçtir: `CONVERTINE_ENGINE_MEMORY_MIB` (64–32768), `CONVERTINE_ENGINE_PROCESSES` (1–128). PATH boş/göreli girdileri kullanılmaz. LibreOffice/Pandoc varsayılan kurulum klasörleri ve LibreOffice HKLM kaydı da aranır. Arşiv oran 1000 sınırı varsayılan politikada 64 MiB sonrasında uygulanır; mutlak 8 GiB/2 GiB sınırları ve akış denetimi korunur. Bilinmeyen medya süresinde paket/kare sayısı eşleşmesi gerekir. İptal indirme/probe/kilit bekleme ve PDF sayfaları arasında kontrol edilir; süreç içi çözme/sayfa çağrısı bitmeden kesilemez.


## Kurulum, taşınabilir paket ve pencereler

`Convertine_0.1.0_x64-setup.exe` dosyasını normal kullanıcı hesabınızla çalıştırın; masaüstü, `cli/convertine.exe`, iki kullanıcı kılavuzu ve tam bildirimleri kullanıcı başına kurar, yönetici izni gerekmez. MIT VEYA Apache-2.0 lisansını ve üçüncü taraf bildirimlerini okuyun. Explorer menüsü varsayılan olarak seçilidir; kutuyu kaldırabilirsiniz. Masaüstü kısayolu son sayfada isteğe bağlıdır. Sessiz kurulum: `/S /NOEXPLORER /NODESKTOP /D=C:\yol\Convertine` (`/D=` en sonda). Kaldırma işlemi Convertine kayıt defteri girdilerini ve kısayollarını siler; ayarlar/geçmiş yalnız kaldırıcıdaki uygulama verisini sil kutusu seçilirse silinir.

`powershell -ExecutionPolicy Bypass -File scripts/build-portable.ps1` taşınabilir ZIP üretir. ZIP'in tümünü yazılabilir bir klasöre çıkarın. Masaüstü için `convertine.exe`, terminal için `cli/convertine.exe` kullanın. `portable.flag` masaüstü EXE'nin yanında kalmalıdır. İkisi de özel WebView2 profili dahil yanındaki `data/` klasörünü paylaşır; Explorer/başlangıç kayıt girdileri kapalıdır. ZIP içinden veya salt okunur klasörden çalıştırmayın. İsteğe bağlı motorlar `data/engines/` altına gider.

Başka pencere görünürken kapatılan pencere gizlenir; uygulamayı yeniden açmak ana pencereyi geri getirir. Hiç görünür pencere yoksa bekleyen/çalışan dönüşümler, etkin otomasyon veya genel kısayol süreci tepside tutar. İpucu kuyruk sayısı/ilerlemesini gösterir. İşler bitince başka arka plan özelliği yoksa süreç çıkar; menüde Aç, Otomasyonları duraklat ve Çık bulunur. `convertine.exe --quick "C:\foto\resim.jpg"` bağımsız hızlı paneli açar. 1.000 üzeri seçim için görünür sınır bildirimi çıkar; sonraki seçimden önce paneli temizleyin.

## Ayarlar,  sorun giderme

Ayarlar: gerçek TR/EN arayüz, açık/koyu tema ve vurgu, eşzamanlı işler, CPU yüzdesi, çözülen görüntü bellek bütçesi, ara dosya klasörü, donanım kodlayıcı izni, kalite/emek/metadata varsayılanları, çıktı klasörü, kaynak klasör yapısı, çakışma politikası, geçmiş saklama, başlangıç ve bildirim tercihleri. Kaydet düğmesi kalıcılaştırır. Geçerli dönüşüm ayarlarını varsayılan yap düğmesi tüm biçim seçeneklerini alır. Ara işler seçilen klasörü kullanabilir; son yarım dosya atomik yayım için daima çıktı klasöründedir. CLI bellek sınırı `CONVERTINE_MEMORY_MIB` ile değiştirilebilir. Donanım kodlayıcıları gerçek testten geçmelidir. CLI profilleri aynı SQLite dosyasını kullanır; açık CLI dönüşüm bayrakları belgelenen varsayılanlarını korur.

Normal veri `%APPDATA%\com.convertine.desktop` altındadır. Mutlak `CONVERTINE_DATA_DIR` ayrı bir çalışma alanı sağlar; bu kipte Explorer/başlangıç değişikliği kapalıdır. Yerel JSON günlükleri dört adet 2 MiB dosyayla sınırlıdır. Hata raporu düğmesi seçtiğiniz yere ZIP yazar: günlük, uygulama/motor sürümleri, işletim sistemi/mimari; girdi içeriği, kuyruk ve profil veritabanı eklenmez. Mutlak/göreli yollar, yalın dosya adları ve güvenilmeyen hata alanları varsayılan olarak sansürlenir; teknik codec/lisans açıklamaları korunur. Kişisel yollar yalnız açık kutu onayıyla eklenir. Paylaşmadan önce kendiniz inceleyin. Telemetri, yükleme ve otomatik güncelleme ağı yoktur.

**Güncellemeleri denetle** yalnız tıklanınca `googIeuser/convertine` GitHub Releases API'sini sorgular ve anlamsal sürümleri karşılaştırır. Aynı/eski sürümde “güncel” der, yalnız daha yeni sürümde sürüm sayfası bağlantısı gösterir. Ağ/proxy/404 hatası görünür; otomatik kurulum yapılmaz. İmzalama anahtarı oluşturulmadı ve pakete eklenmedi. İmzalı dağıtım için kendi Windows kod imzalama sertifikanızı güvenli ortamda saklayıp EXE/NSIS'i imzalayın, hash ve lisansları yayımlayın. Gelecekte Tauri updater eklenirse ayrıca haricen yönetilen özel anahtar ve dağıtılan açık anahtar gerekir; bu sürümde updater etkin değildir.

Hedef görünmüyorsa Ayarlar → Motorlar'a bakın. Eksik motor sessizce indirilmez. Kayipsız çıktı büyüyebilir. Akış atılması tüm işin kayıpsız sayılmasını engeller. Kilitli dosyalar artan beklemeyle sınırlı sayıda denenir; kalıcı kilidi giderdikten sonra kuralı kapatıp açın. Çevrimdışı klasörler yeniden izlenir. Etkinlik listesinde filtre/çıktı/yinelenen/sınır nedenleri yer alır. Hash önbelleği yol/boyut/mtime sürümüne bağlıdır. Geçmiş varsayılanı 90 gün / 20.000 tamamlanan iş; bekleyen işler korunur. Otomasyon dedupe ve çıktı kimlikleri geçmiş silinse de kalır; dedupe yalnız kendi kuralıyla sona erer.

Profil içe aktarma önce önizlenir. CLI aynı adları varsayılan olarak reddeder; yeni ad seçilebilir. Değiştirme ve UNC/üzerine yazma riskleri açık onay ister: `convertine profiles import profiles.json --preview`, ardından `--collisions rename`; inceleyerek değiştirmek için `--collisions replace --confirm-risks`. `--profile`, `--to` veya `--conflict` ile birlikte kullanılamaz. `--output` profil klasörünü açıkça değiştirir; codec/adlandırma/çakışma profilden gelir. `convertine batch girdi --to webp --recursive --keep-structure --output çıktı` göreli kaynak klasörlerini korur.

Son dağıtım ve kararlılık kanıtı: [docs/PHASE4.md](PHASE4.md). Önceki doğrulamalar: [docs/PHASE3.md](PHASE3.md).

Her iki paket için çalışma önkoşulu: WebView2 ve burada kullanılan MSVC 14.44 kadar yeni **Microsoft Visual C++ v14 x64 Redistributable**. `dumpbin /DEPENDENTS`, MSVCP140 / VCRUNTIME140 / VCRUNTIME140_1 bağımlılıklarını doğruladı. Pakete eklenmez ve otomatik indirilmez. Eksikse [Microsoft'un resmi indirme sayfasını](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170) kullanın. Convertine kurucusu kullanıcı başınadır ve yönetici istemez; eksik sistem çalışma zamanı ayrıca makine sahibi tarafından kurulmalıdır.


Başlangıçta kaydedilmiş ayarlar toparlanabilir: iş/kaynak değerleri mevcut makineye göre sınırlanır, kullanılamayan ara dizin bırakılır, bozuk JSON yerine varsayılanlar uygulanır. Arayüzde bildirim gösterilir; önceki JSON özel ayar veritabanında korunur. Kaydetme sıkı doğrulama kullanır. Donanım izni core planlamasında arayüz, profil, otomasyon ve CLI için uygulanır. İsteğe bağlı tamamlanma bildirimi, biten toplu işlem başına birleştirilir.

Yayın derlemesinde `scripts/build-desktop.ps1` / `scripts/build-portable.ps1` (CLI için `scripts/release_build.py`) kullanılmalıdır; Rust ve native MSVC kaynak yollarını eşler. Yayın kapısı iki kodlamayı, sıkıştırılmış ZIP üyelerini, açılmış NSIS içeriğini ve Git yayın adaylarını tarar. NSIS’i çevrimdışı incelemek için geliştiricide 7-Zip uyumlu CLI bulunmalıdır; uygulamaya eklenmez. Doğrudan, eşlenmemiş Cargo çıktısını yayımlamayın.
