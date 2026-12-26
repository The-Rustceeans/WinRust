<p align="center"><img src="assets/logo.svg" alt="WinRust" width="120"></p>

<h1 align="center">WinRust</h1>

<p align="center"><b>Gereksiz yüklerden arınmış Windows.</b><br>Görev çubuğu, Dosya Gezgini, dosya arama ve Görev Yöneticisi Rust ile yeniden yazıldı. Windows’ta doğrudan çalışan küçük ve hızlı araçlar.</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><img src="https://img.shields.io/github/v/release/HuhDept/WinRust?style=for-the-badge&logo=github&label=sürüm&color=B7410E" alt="Son sürüm"></a>
  <a href="https://github.com/HuhDept/WinRust/releases"><img src="https://img.shields.io/github/downloads/HuhDept/WinRust/total?style=for-the-badge&label=indirme&color=0078D4" alt="İndirmeler"></a>
  <a href="https://trendshift.io/repositories/364300?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-364300"><picture><source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust&amp;theme=dark"><img src="https://trendshift.io/api/badge/trendshift/repositories/364300/daily?language=Rust" alt="WinRust | Trendshift" width="127" height="28"></picture></a>
  <a href="https://github.com/HuhDept/WinRust/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HuhDept/WinRust/build.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=derleme" alt="Derleme"></a>
  <a href="https://discord.gg/5H4r7kBsxP"><img src="https://img.shields.io/badge/Discord-katıl-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>
<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square" alt="Windows 10 | 11 x64">
  <img src="https://img.shields.io/badge/dil-Rust-B7410E?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/gerektirmez-.NET%20%C2%B7%20Electron-6E5494?style=flat-square" alt=".NET ve Electron gerektirmez">
  <img src="https://img.shields.io/badge/lisans-MIT%20%7C%20Apache--2.0-555?style=flat-square" alt="Lisans">
  <a href="https://github.com/HuhDept/WinRust/stargazers"><img src="https://img.shields.io/github/stars/HuhDept/WinRust?style=flat-square&logo=github&color=E3B341" alt="Yıldızlar"></a>
</p>

<p align="center">
  <a href="https://github.com/HuhDept/WinRust/releases/latest"><b>WinRust.exe dosyasını indir</b></a> ·
  <a href="#kurulum">Kurulum</a> ·
  <a href="#hangi-bileşenler-kuruluyor">Bileşenler</a> ·
  <a href="#performans-ölçümleri">Performans ölçümleri</a> ·
  <a href="#topluluk">Topluluk</a> ·
  <a href="https://discord.gg/5H4r7kBsxP">Discord</a> ·
  <a href="CODE_SIGNING.md">Kod imzalama politikası</a>
</p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <a href="README.fr.md">Français</a> · <b>Türkçe</b> · <a href="README.it.md">Italiano</a></p>

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Normal stilinde WinRust masaüstü. Mavi ve turuncu duvar kâğıdının üzerinde Rust Explorer ve Ayarlar, altta uygulama simgelerini, işlemciyi ve belleği gösteren çubuk" width="100%"></p>

> [!WARNING]
> **Başlamadan önce okuyun.** WinRust, Windows Search hizmetini devre dışı bırakır, görev çubuğunu gizler ve Explorer’ın Windows kabuğu olarak çalışmasını durdurabilir. Çalıştırılabilir dosyada kod imzası bulunmadığından SmartScreen uyarı verir. Kurulum programı önce bir geri yükleme noktası oluşturmaya çalışır. Windows bunu yalnızca Sistem Koruması açıksa ve 24 saatte en fazla bir kez yapar. Bu nedenle WinRust’ı önce yedek bir bilgisayarda veya sanal makinede deneyin.
>
> Yalnızca [GitHub sürümlerinden](https://github.com/HuhDept/WinRust/releases) indirin. `winrust.com` bize ait değil.

> [!IMPORTANT]
> **Yapay zekâ eğitimi hakkında.** Anthropic’in WinRust’ı veya ürettiğimiz herhangi bir içeriği model eğitiminde kullanmasına izin vermiyoruz. Bu kapsamda kod, belgeler, sorun kayıtları, çekme istekleri ve yorumlar da yer alır. [Açıklamanın tamamını okuyun](ANTHROPIC-AI-TRAINING-REFUSAL.md).

<details>
<summary><b>İçindekiler</b></summary>

- [Neden WinRust?](#neden-winrust)
- [Ekran görüntüleri](#ekran-görüntüleri)
- [Kurulum](#kurulum)
- [Antivirüs uyarıları](#antivirüs-uyarıları)
- [Kaldırma](#kaldırma)
- [Hangi bileşenler kuruluyor?](#hangi-bileşenler-kuruluyor)
- [Stiller](#stiller)
- [Performans ölçümleri](#performans-ölçümleri)
- [Topluluk](#topluluk)
- [Yıldız geçmişi](#yıldız-geçmişi)
- [Katkıda bulunanlar](#katkıda-bulunanlar)
- [Geliştiriciler için](#geliştiriciler-için)
- [WinRust Mağazası](#winrust-mağazası)
- [Lisans](#lisans)

</details>

## Neden WinRust?

**185 kat** daha hızlı arama · Kabuk için **46 MB** bellek · **13** stil · **14** dil

- **Hızlı.** Klasör penceresi 420 ms yerine 60 ms’de açılır. C: sürücüsünün tamamında arama 45 ms sürer. [Ölçümlere bakın](#performans-ölçümleri).
- **Hafif.** Kabuğun tamamı 46 MB bellek kullanır. Testte explorer.exe 366 MB kullandı.
- **Yerel uygulamalar.** Küçük Win32 programları .NET veya Electron gerektirmez.
- **Geri alınabilir ayarlar.** Her değer değiştirilmeden önce kaydedilir ve kaldırma sırasında geri yüklenir. Tek düğmeyle tüm bileşenleri kaldırabilirsiniz.
- **Kişiselleştirme.** Liquid Glass efektli Oxid (BETA) dâhil on üç stil arasından seçim yapın, görünümlerinizi kaydedin, dilediğiniz rengi seçin ve çubuğu ekranın istediğiniz kenarına taşıyın. 15 dil desteklenir.
- **Topluluk.** [Discord’da](https://discord.gg/5H4r7kBsxP) İngilizce ve Rusça yardım alabilir, fikirlerinizi ve masaüstü düzeninizi paylaşabilirsiniz.

## Ekran görüntüleri

<table>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/explorer.webp" alt="Rust Explorer — Sekmeler, Hızlı Erişim, sürücüler ve WinRustDemo proje klasörü"><br><sub><b>Rust Explorer</b> · Sekmeler, Hızlı Erişim, sürücüler ve WinRustDemo proje klasörü</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/task-manager.webp" alt="Görev Yöneticisi — Performans sayfasında işlemci grafiği, bellek, diskler, Ethernet ve GPU"><br><sub><b>Görev Yöneticisi</b> · Performans sayfasında işlemci grafiği, bellek, diskler, Ethernet ve GPU</sub></td>
</tr>
<tr>
<td width="50%" valign="top"><img src="docs/screenshots/settings.webp" alt="WinRust Ayarları — kenar çubuğu ve Ekran ve Sistem genel görünümü"><br><sub><b>Ayarlar</b> · Ekran, ses, güç, depolama ve ağ seçenekleri</sub></td>
<td width="50%" valign="top"><img src="docs/screenshots/personalization.webp" alt="WinRust Ayarları’nın 13 stilin önizlemelerini gösteren Kişiselleştirme sayfası"><br><sub><b>Kişiselleştirme</b> · 13 stilin tamamı, kendi renkleriniz ve dil seçimi</sub></td>
</tr>
</table>

## Kurulum

1. [En son sürümden](https://github.com/HuhDept/WinRust/releases/latest) `WinRust.exe` dosyasını indirin (Windows 10 veya 11, x64).
2. Dosyayı yönetici olarak çalıştırın.
3. Kurulum penceresi küçük bir masaüstüne benzer. Her pencere ve görev çubuğu birer bileşeni temsil eder. İstediklerinizi seçip **Yükle (Install)** düğmesine basın. WinRust kurulu değilse disk analizi, fotoğraf görüntüleyici ve Ayarlar önceden seçilidir. Bunlar Windows’ta hiçbir şeyi değiştirmez veya kaldırmaz. Kurulu bir bileşeni kaldırmak için üzerine tıklayın. Kurulum programı Windows’ta bir öğeyi değiştirmeden veya kaldırmadan önce ne yapacağını açıklayıp onay ister. Bileşenler bağımlılık sırasına göre kurulur. Bir bileşenin atlanması veya kurulamaması diğerlerini etkilemez. İşlem sonunda her pencere kendi sonucunu gösterir.

**Önce denemek için** henüz hiçbir bileşen kurulmamışken **Yüklemeden 15 dakika dene** seçeneğini kullanın. Çubuk, Başlat ve hızlı ayarlar geçici bir klasörden çalışır. Süre dolunca kapanır ve Windows görev çubuğu geri gelir. Hiçbir şey kurulmaz.

<details>
<summary><b>Güncellemeler, dil seçimi ve diğer kurulum bilgileri</b></summary>

Windows Search isteğe bağlıdır. Bu hizmetin çıkarıldığı sadeleştirilmiş bir Windows sürümünde (örneğin bir LTSC kalıbında) kurulum uyarı vererek ilgili adımı atlar ve devam eder.

Kullanıcı Hesabı Denetimi (UAC) **başka bir yöneticinin** parolasını isterse kullanıcıya özel ayarlar yine oturum açmış kullanıcıya uygulanır. Bunlara başlangıç girdileri, zamanlanmış görevler, PowerShell profili ve arama izinleri dahildir. Kurulum programı oturum açan kullanıcıyı belirleyemezse hiçbir değişiklik yapmadan durur.

**Otomatik güncellemeler.** İlk kurulumdan sonra `WinRust-update` adlı zamanlanmış görev, SYSTEM hesabıyla UAC istemi göstermeden sistem açılışında ve çevrimiçiyken her saat başı son sürümü denetler (`rs-du`’nun 30 günlük karantina temizliğini de arka planda başlatır). Yeni `WinRust.exe` dosyasını ve sürümle ayrıca dağıtılan programları indirir. Her dosyayı proje anahtarıyla imzalanmış dosya listesine göre doğrular. Değiştirilmiş veya imzasız sürümleri reddeder. Yeni `WinRust.exe` yalnızca önceden kurulmuş ve pakettekinden farklı olan dosyaları değiştirir. Açık programlar bir sonraki çalıştırmada, örneğin oturum açıldığında veya bilgisayar yeniden başlatıldığında yeni sürüme geçer. Günlük için `%ProgramData%\plugin-launcher\install.log` dosyasındaki `autoupdate:` satırlarına bakın. Otomatik güncellemeleri kapatmak için Görev Zamanlayıcı’da `WinRust-update` görevini devre dışı bırakın. **WinRust’ı kaldır** seçeneği bu görevi siler.

**Güncel `main` derlemeleri.** Bir sonraki sürümden önce birleştirilmiş düzeltmeleri denemek için her `main` gönderiminde **Actions → `build`** altında yüklenen **`WinRust`** (x64) ve **`WinRust-arm64`** paketlerini indirebilirsiniz.

**Elle güncelleme.** Sürümler sayfasından yeni `WinRust.exe` dosyasını indirin, yönetici olarak çalıştırın ve ilk sayfada **Güncelle… (Update…)** düğmesine basın. Düğme, kurulu bileşenlerden en az biri pakettekinden farklıysa görünür. Farklı bileşenler işaretlidir. Değişmesini istemediklerinizin işaretini kaldırıp **Güncelle** düğmesine basın. Ayarlarınız ve Windows’un kaydedilmiş ilk değerleri korunur.

**Dil seçimi.** Kurulum programı İngilizce açılır. Pencerenin köşesindeki açılır menüden **Türkçe** seçebilirsiniz. Desteklenen diller İngilizce, Rusça, Japonca, Brezilya Portekizcesi, Basitleştirilmiş Çince, Çekçe, İspanyolca, Almanca, Fransızca, Türkçe, Geleneksel Çince (Tayvan), Korece, Ukraynaca, Arapça ve İtalyancadır. Çevirisi eksik metinler İngilizce görünür. Aynı listeye çubuktaki dişli simgesinden **Bar settings → Language** (Çubuk ayarları → Dil) veya rust-settings uygulamasında **Kişiselleştirme → Arayüz dili** üzerinden ulaşabilirsiniz.

Seçim `%ProgramData%\WinRust\lang.txt` dosyasına kaydedilir (`en`, `ru`, `ja`, `pt`, `zh`, `cs`, `es`, `de`, `fr`, `tr`, `zh-TW`, `ko`, `uk`, `ar`, `it`). Çalışan tüm WinRust programları bir saniye içinde yeni dile geçer. Yeniden başlatmak gerekmez. Pencere açılırken oluşturulan menüler ve sütun başlıkları gibi metinler pencereyi yeniden açtığınızda güncellenir.

</details>

## Antivirüs uyarıları

Bazı antivirüsler (Kaspersky, ESET ve VirusTotal’daki bazı tarama motorları) `WinRust.exe` dosyasını şüpheli olarak işaretleyebilir veya paketten çıkan programlardan birini silebilir. Proje ekibine göre bu uyarılar bilinen bir zararlı yazılım imzasından ziyade sezgisel tespitlere dayanıyor. Ekibin sıraladığı olası nedenler şunlar.

- Çalıştırılabilir dosyanın henüz kod imzası yok.
- Tüm programlar tek dosyada taşınıyor ve kurulum sırasında çıkarılıyor.
- WinRust, Windows kabuğunun görevlerini üstleniyor. Oturum açıldığında programlarını zamanlanmış görevlerle başlatıyor, Windows tuşuyla kullanılan kısayolları dinliyor, Explorer ve Windows Search’ü durduruyor.

İndirdiğiniz dosyayı kontrol etmek için `Get-FileHash WinRust.exe` çıktısını aynı sürümün `manifest.txt` dosyasındaki özet değeriyle karşılaştırın. Değerler eşleşmelidir. Projenin anahtarıyla imzalanan bu listeyi otomatik güncelleyici de denetler. Kaynak kodun tamamı bu depoda bulunur. Sürekli entegrasyon sistemi (CI) gönderilen her değişikliği derleyip test eder.

Kurulum programı bir dosyanın kaldırıldığını bildirirse proje ekibi antivirüs karantinasını kontrol etmenizi, yanlış alarm olduğunu doğruladığınız dosyayı geri yüklemenizi ve durumu antivirüs üreticisine bildirmenizi öneriyor. Çoğu üreticinin bunun için bir web formu var.

## Kaldırma

- Kurulum programının ilk sayfasındaki **WinRust’ı kaldır (Remove WinRust)** seçeneği Windows Search’ü, görev çubuğunu, Explorer’ı ve hizmetleri eski hâline getirir.
- Kurulum programı yoksa (örneğin antivirüs sildiyse) **Ayarlar → Uygulamalar → Yüklü uygulamalar → WinRust → Kaldır** yolunu izleyin.
- Tek bir eklentiyi kaldırmak için `plugin-launcher uninstall <plugin>` komutunu kullanın. [Komut satırı bölümüne bakın](#komut-satırı).
- **Görev çubuğu veya masaüstü kaybolursa** Ctrl+Alt+Del → Görev Yöneticisi → Yeni görevi çalıştır yolunu izleyip `explorer.exe` yazın. Ardından kurulum programını açıp **WinRust’ı kaldır** düğmesine basın.

Kaldırma sırasında `rust-explorer`, hizmetlerin başlangıç ayarlarını ve svchost gruplama eşiğini kurulumdan önce kaydedilen değerlere döndürür. Başlangıç ayarları değişen hizmetler de önceki çalışma durumuna göre başlatılır veya durdurulur. Eski sürümler yalnızca kaydettikleri değerleri geri yükleyebilir.

**Önemli.** `purge` ile kaldırılan uygulamalar geri yüklenmez.

## Hangi bileşenler kuruluyor?

<details>
<summary><b>Tüm bileşenleri ve Windows’ta yaptıkları değişiklikleri göster</b></summary>

### rust-search

Alt+Boşluk ile tüm NTFS sürücülerinde dosya arayın. topbar kuruluysa Win+R, geçmiş ve Tab ile klasör tamamlama özelliklerini içeren Çalıştır modunu açar. Ctrl+Shift+Enter komutu yönetici olarak çalıştırır. Win+S ve Win+Q da aramayı açar.

Dosya sonuçlarının üzerinde hesap makinesi (`2+2*2` yazın, Enter ile sonucu kopyalayın), ada göre Windows araçları ve ayarları, program sonlandırma (`kill <name>`) ve mod komutları görünür.

**Mod mağazası** Başlat’ın üst kısmına sabitlenmiştir. `mods` yazarak da açabilirsiniz. Topluluğun WinRust mod dilinde hazırladığı modlar kısayollar, arama komutları, zamanlayıcılar, pencere, pil veya pano değişikliklerine verilen tepkiler, çubuk araçları ve metin kısaltmalarını genişletme işlevleri sunar. Modlar yalıtılmış ortamda çalışır. İzinler kurulumdan önce gösterilir. İncelenip imzalanan modlar **✓ Moderatör tarafından kontrol edildi** etiketi taşır. [Kendi modunuzu oluşturun](mods/README.md).

- Sonuçlardan çıkarmak istediğiniz konumları `%APPDATA%\WinRust\search-exclude.txt` dosyasına satır başına bir tane yazın. `D:\Builds` klasörü ve içeriğini, `W:` tüm sürücüyü, `node_modules` ise her konumda bu adı taşıyan dosya ve klasörleri dışlar. Değişiklik bir sonraki aramada geçerlidir.
- Bir sürücünün dizine eklenmesini durdurmak için Görev Zamanlayıcı’yı yönetici olarak açıp `rs-search-<letter>` görevini devre dışı bırakın. Güncelleme ve yeniden kurulum bu tercihi korur.
- Dosya içeriğinde aramak için `text:phrase *.rs C:\folder` kullanın. Uzantı ve klasör isteğe bağlıdır. Varsayılan konum kullanıcı profilinizdir. Düz metin, PDF ve Office belgeleri en son değiştirilenlerden başlanarak okunur. Arka planda içerik dizini oluşturulmaz. İlk arama dosyaları okuduğundan ve antivirüs her dosyayı açılırken taradığından dakikalar sürebilir. Sonrakiler saniyeler sürer. Veriler `%LOCALAPPDATA%\rs-search\content.bin` dosyasında saklanır. Yüz binlerce dosya için birkaç yüz MB gerekebilir.

**Windows’ta yapılan değişiklikler.** Windows Search hizmeti devre dışı bırakılır, SearchHost.exe engellenir ve görev çubuğundaki arama kutusu gizlenir.

### rtaskmgr-win32

Ctrl+Shift+Esc ile Görev Yöneticisi açılır. Sistem dosyasına dokunulmadan `taskmgr.exe` çağrıları bu uygulamaya yönlendirilir. **rs-du** disk temizleyicisi de kurulur (30 günlük karantina saatlik güncelleme görevi tarafından arka planda temizlenir; sürücü harfi verilmeyen `--restore` / `--purge` tüm sürücüleri kapsar). Ayarlardan birden çok işlemi veya işlem ağacını sonlandırma onayı da kapatılabilir.

**Hız** sayfasında isteğe bağlı, geri alınabilen ayarlar bulunur.

- Oyun ve İş profilleri arka plan hizmetlerini durdurabilir, başlatıcıları ve eşitleme uygulamalarını kapatıp yeniden başlatabilir. Oyun profili açıkken bir işlemci çekirdeğini meşgul eden arka plan programları verimlilik moduna alınır.
- Beklemedeki bellek önbelleği hemen veya topbar çalışırken otomatik temizlenebilir.
- Windows Başlat menüsü, Pencere Öğeleri ve Telefon Bağlantısı işlemleri engellenebilir. Üçüncü taraf güncelleyicilerin yerine haftada bir `winget upgrade` çalıştırılabilir.
- Derleme önbellekleri ve oyun kitaplıkları Defender taramalarının dışında tutulabilir. NTFS’te son erişim zamanı ve 8.3 biçimindeki kısa adlar kapatılabilir. Reklamları engelleyen bir hosts dosyası kullanılabilir.
- Store uygulamalarının arka planda çalışması, eşler arası güncelleme paylaşımı ve başlangıç gecikmesi kapatılabilir. Defender’ın zamanlanmış taramaları düşük önceliğe alınabilir.
- Sanallaştırma tabanlı güvenlik ve bellek bütünlüğü onayınızla kapatılabilir. Bu işlem oyunları hızlandırabilir ancak **çekirdek korumasını zayıflatır**.

**Başlangıç** sayfası oturum açma ve sistem başlangıcı görevlerini, otomatik başlayan üçüncü taraf hizmetlerini ve Windows açılış günlüğüne göre her birinin son açılışlara eklediği süreyi gösterir. **Ne yavaşlatıyor?** sayfasında sürücü süreleri (DPC ve kesmeler), yanıt vermeyen pencereler, disk yavaşlığı ve açılış süreleri görünür. Kaldırma işlemi bu değişiklikleri geri alır.

### topbar

Windows 11 tarzı çubukta pencereler, saat, ses düzeyi ve menüler bulunur. Explorer kapalıyken de bildirimler görünür. Bildirime tıklayarak metnin tamamını okuyabilirsiniz. Ağ listesinde VPN düğmesi vardır.

- Arama, Görev Görünümü ve dişli simgesini gizleyebilir, geniş arama alanını veya dokunmatik klavye düğmesini açabilir, metin boyutunu ayarlayabilirsiniz.
- Uygulamaları ortalayabilir, her çubukta yalnızca o monitörün pencerelerini gösterebilir, birden çok pencerenin önizlemesini tıklayarak açabilirsiniz. PrtSc ile bölge yakalayabilir, Alt+Tab’da fareyle üzerine gelme davranışını ve mağaza duyurusunu kapatabilirsiniz.
- v0.8.7 ile sürüklerken pencere yerleşim önizlemesi, Explorer olmadan Win+ok tuşları, Görev Görünümü’nden sanal masaüstlerine erişim ve uygulama atlama listeleri eklendi. Dosyayı bir uygulamanın düğmesine bırakırsanız o uygulamada açılır.
- Hızlı ayarlarda VPN kutucuğu ve ses düzeyi karıştırıcısı, tarih alanının altında takvim bulunur. Kilitleme, uyku ve kapatma öncesi onay istenebilir. Geri Dönüşüm Kutusu düğmesi ve GPU göstergesi eklenebilir. Bildirim alanı simgelerinin boyutu ve aralığı ayarlanabilir.
- Win+Shift+S ile bir bölgeyi, pencereyi veya tüm ekranı görüntü ya da video olarak yakalayabilirsiniz. Win+Shift+R kaydı başlatır ve bitirir. Sistem sesiyle ve isterseniz mikrofonla birlikte kaydedilen MP4 dosyaları `Videos\Screen Recordings` klasörüne gider.

**Windows’ta yapılan değişiklikler.** Standart görev çubuğu gizlenir. **reshell** ve **rs-du** kurulur. PowerShell profilinize `zoxide`, `grep`=rg, `ll`=eza ve `cat`=bat için bir bölüm eklenir. İlgili araçlar yoksa bölüm etkisizdir. topbar beklenmedik biçimde kapanırsa reshell Windows görev çubuğunu geri getirir.

| Kısayol | İşlev |
|---|---|
| Win+Ctrl+1/2/3 veya Win+&#96; | Masaüstleri arasında geçiş |
| Win+1…9 | Çubuktaki ilgili uygulamayı açma |
| Win+D | Masaüstünü gösterme |
| Win+I | Ayarlar’ı açma |
| Win+E | Dosya yöneticisini açma |

**rust-settings** de kuruluysa **Çubuk ayarları**, WinRust Ayarları içindeki **Topbar** sayfasını açar (8 kartlık düzen, canlı önizlemeler, yerel çubuk menüsü düzenleyicisi ve saat/ses simgesi görünürlük anahtarları). **rust-settings** olmadan dişli simgesi veya sağ tıklama menüsündeki **Çubuk ayarları** seçeneği bağımsız ayar penceresini açar. Sol tarafta şu bölümler bulunur.

- **Tema ve renkler** ile stili, çubuk ve pencere renklerini, çubuğun opaklığını ayarlayın.
- **Kayıtlı görünümler** ile kendi görünümlerinizi kaydedin ve aralarında geçiş yapın.
- **Konum ve boyut** ile ekran kenarını, otomatik gizlemeyi, çubuk, simge ve yazı boyutunu seçin.
- **Çubuktaki düğmeler** ile düğmeleri ortalayın veya Windows 10’daki gibi sola hizalayın, Başlat’ı en sola alın ve hangi düğmelerin görüneceğini seçin.
- **Pencereler ve bildirimler** ile pencere tutturmayı, döşemeyi, her monitörde çubuk gösterimini ve Alt+Tab davranışını ayarlayın.
- **Dil** ve **Sıfırla** bölümleri de bulunur.

Değişiklikler hemen uygulanır. Ok tuşları, Enter, Tab ve Esc kullanılabilir. Uygulama düğmelerini sürükleyerek sıralayabilirsiniz. Başlat, uygulamaları Başlat menüsündeki klasörlerine göre gruplar. Sabitlenenler üstte, diğerleri listede kalır. Geniş arama alanına doğrudan yazabilirsiniz. Sonuçlar alanın üzerinde açılır. İşlemci ve bellek göstergeleri yerleşiktir. Her ek monitörün çubuğunda kendi bildirim simgeleri gösterilebilir. Bir pencereyi sürüklerken farenin orta tuşuna basarsanız pencere sonraki monitöre taşınır.

Ayrıca çubukta çalan parçayı gösteren [View Bar Spotify](plugins/view-bar-spotify/README.md) aracını da kurar (`viewbar` açar, `viewbar off` kapatır).

### rust-explorer

Sekmeli dosya yöneticisini ve masaüstünü sağlar. Sol bölmede Geri Dönüşüm Kutusu, WSL ve OneDrive bulunur. Klasörleri Terminal’de veya VS Code’da açabilir, tüm klasörleri tek pencerede toplayabilir, telefonla bilgisayar arasında dosya kopyalayabilirsiniz. F11 tam ekranı açar. Ctrl+Y geri alınan işlemi yineler. Dosyalar arka planda Geri Dönüşüm Kutusu’na taşınır. `\\server` ile paylaşımları listeleyebilir, ağ klasörlerini sabitleyebilir masaüstü simge düzenlerini kaydedip geri yükleyebilir, sağ tuşla sürükleme menüsünü (Geri Dönüşüm Kutusu ve yürütülebilir dosyalar için onaylı) ve kilitli sürücülerde BitLocker kilit açma istemini kullanabilirsiniz.

**topbar gerektirir.** Klasör ve sürücüler rust-explorer ile açılır. **Explorer artık Windows kabuğu olarak çalışmaz.** topbar çalışmayı durdurursa Explorer kendiliğinden geri gelir. Yeni kurulumlarda özgün değerler yedeklenebiliyorsa InventorySvc ve DoSvc hizmetlerinin başlangıç ayarlarıyla svchost gruplama eşiği değiştirilir.

- Yerleşik kopyalama aracı SSD’lerde birden çok dosyayı eş zamanlı, büyük dosyaları arabelleksiz kopyalar. İlerleme durum çubuğunda görünür.
- Sağ tıklama menüsünden **ZIP olarak sıkıştır** (tüm çekirdekler) veya **Buraya çıkar** (ZIP ve 7z) seçilebilir. WinRust kendi ZIP motorunu kullanır. `.zip` dosyalarını klasör gibi gezebilir, içlerinden dosya kopyalayabilir veya açabilirsiniz.
- Diğer programlardaki **Klasörde göster** komutu dosyayı seçer. İndirilenler, Belgeler, Masaüstü, Resimler, Müzik, Videolar ve sabitlenmiş klasörlerde açık pencere yokken de çalışır. Farenin geri ve ileri düğmeleri desteklenir.
- Masaüstüne sağ tıklayarak simge ve metinleri gizleyebilir veya boyutlandırabilir, Görüntü ayarları ve Kişiselleştir seçeneklerine ulaşabilirsiniz. Masaüstü ve klasör menülerinden o konumda cmd veya PowerShell’i yönetici olarak açabilirsiniz.
- Telefonlar ve kameralar Taşınabilir cihazlar altında görünür. İçeriklerine göz atabilir ve dosyaları açabilirsiniz.

### rust-explorer-app

Yalnızca rust-explorer dosya yöneticisini standart Windows görev çubuğuyla kullanmanızı sağlar. Başlat’ta **WinRust Explorer** adıyla görünür. topbar gerektirmez. Sadece program dosyası ve kısayol ekler.

### wiztree

Disk kullanımını harita üzerinde gösterir. Başlat’ta **WinRust Disk** adıyla görünür. Sadece program dosyası ve kısayol ekler.

### photoview

Hızlı bir fotoğraf görüntüleyicisidir. **Birlikte aç** menüsüne eklenir. Varsayılan görüntüleyici değişmez.

### wintools

WinRust temasına uyan Not Defteri, Hesap Makinesi, Kayıt Defteri Düzenleyicisi, Olay Görüntüleyicisi, Aygıt Yöneticisi, Disk Yönetimi, medya oynatıcı ve açılır bildirimler sunar. Disk Yönetimi yalnızca sistem dışı birimleri biçimlendirir, yeniden boyutlandırır, oluşturur veya siler. Yalnızca kendi bildirimlerini gösterir.

IFEO üzerinden Not Defteri, Hesap Makinesi, regedit, Olay Görüntüleyicisi, Aygıt Yöneticisi, Disk Yönetimi ve Windows Media Player çağrıları bu araçlara yönlendirilir. Kaldırıldığında özgün uygulamalar geri gelir.

### rust-settings

Rust ile yazılmış Ayarlar uygulaması şu seçenekleri sunar.

**WinRust görünümlü terminal:** Kişiselleştirme sayfasındaki anahtar, Windows Terminal’de cmd ve PowerShell’e stilinizin renklerini verir ve cmd açılınca logo ile sistem özeti gösterilir (AutoRun değeriyle; anahtarı kapatmak onu kaldırır).

- Çözünürlük, yenileme hızı, gece ışığı, ekranları sürükleyerek düzenleme, ses düzeyi, uygulama başına ses ve cihaz seçimi, güç planı, sürücü alanı ve (`topbar` kuruluysa) **Topbar** ayarları.
- Ağ bağdaştırıcıları, her bağdaştırıcı için Wi-Fi (parola veya 802.1X), VPN, ara sunucu, mobil etkin nokta adı ve parolası, Bluetooth ve Bluetooth ile dosya aktarımı. Her bağdaştırıcının aldığı ve gönderdiği veri miktarı da gösterilir.
- Boyut ve yükleme tarihiyle uygulamalar, Windows Update, disk temizleme, tema, kısayolların özeti ve Hakkında sayfası.
- **Sağ tıklama menüsü** sayfasında programların menüye eklediği öğeleri devre dışı bırakabilirsiniz. Değişiklik geri alınabilir ve dosya yöneticisi yeniden başlatıldığında uygulanır.
- **Güvenlik** sayfasında antivirüs, güvenlik duvarı, SmartScreen, bellek bütünlüğü, Güvenli Önyükleme ve TPM durumuyla son tespitler görünür. Hızlı, tam veya klasöre özel tarama yapabilir ve virüs tanımlarını güncelleyebilirsiniz. Korumayı kapatma seçeneği Windows’un kendi penceresini açar.
- **Canlı duvar kâğıtları.** Kişiselleştirme sayfası Wallpaper Engine’de abone olduğunuz videoları listeler. Seçtiğiniz video masaüstü simgelerinin arkasında oynar. Her ekran için ses düzeyi, hız, doldurma veya sığdırma ve oyunlarda ya da tam ekranda duraklatma ayarları yapılabilir. Sahne ve web türündeki duvar kâğıtları desteklenmez. **Video ekle…** ile kendi videolarınızı da kullanabilirsiniz.

Yalnızca dosya ve kısayol eklenir. Win+I ve çubuk menüleri WinRust Ayarları’nı açar. Az kullanılan birkaç sayfa için Windows Ayarları açılmaya devam eder.

### rust-shortcuts

Başlat menüsündeki **WinRust Shortcuts** ile kayıtlı altı aracın (`rust-search`, `topbar`, `rust-explorer`, `rtaskmgr-win32`, `photoview`, `wiztree`) genel ve pencere içi kısayollarını görüntüleyip değiştirebilirsiniz. Tuş birleşimlerini kaydetme, çakışma denetimi, değişiklikleri anında uygulama ve varsayılanlara dönme desteklenir.

Program dosyası, kısayol ve `%APPDATA%\WinRust\shortcuts.txt` eklenir. Standart Windows, iletişim kutusu ve kabuk kısayolları (`Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Ctrl+A`, `Esc`, `Shift+Delete`, `Alt+Tab`, `Win+1..9` vb.), `wintools`, `rust-settings` ve `rust-search` mod kısayolları bilinçli olarak bu dosyanın dışında tutulur.

### debloat

Telemetriyi ve ilgili zamanlanmış görevleri, tanılamayı, Copilot’u, Recall’u, Başlat reklamlarını ve Edge’in arka planda çalışmasını kapatır. Hizmetler, zamanlanmış görevler ve kayıt defteri ilkeleri değişir. Önceki değerler kaydedilir ve kaldırma sırasında geri yüklenir. Yalnızca komut satırından `install debloat --yes` ile kullanılabilir.

### purge

Tiny11 gibi Clipchamp, Haberler, Hava Durumu, Xbox ekran katmanları, Cortana, Pencere Öğeleri, Skype ve benzeri önceden yüklenmiş uygulamaları ve telemetri görevlerini kaldırır.

**Bu işlem geri alınamaz.** Uygulamalar tüm kullanıcı hesaplarından ve Windows kalıbından kaldırılır. Store, Ayarlar, Başlat ve çalışma zamanları korunur. Önce `purge.exe` çalıştırın. Parametresiz çalıştırıldığında yalnızca liste gösterir. Yalnızca komut satırından `install purge --yes` ile kullanılabilir. OneDrive, Edge ve Outlook, Teams gibi sık kullanılan uygulamalar için komut `purge.exe --apply --onedrive --edge --all` şeklindedir.

### Masaüstü menüleri

WinRust masaüstünde boş bir alana sağ tıklayıp **Simge menülerinde WinRust temasını kullan** seçeneğini etkinleştirin. Simge bağlam menülerinin üst düzeyi geçerli görünüme uyar. Varsayılan olarak kapalı olan bu seçenek menüyü bir sonraki açışınızda uygulanır. Kabuk komutları ve uzantı alt menüleri normal işleyişini korur. Kendi öğelerini çizen uzantılar bunu sürdürür.

Kaldırma işlemi değişikliklerden önce kaydedilen ayarları geri yükler. `purge` işlemi bunun dışındadır.

</details>

## Stiller

Çubuğun sol ucundaki dişli simgesi **Çubuk ayarları** penceresini açar. **Tema** sayfasında seçtiğiniz stil çubuğa, dosya yöneticisine (rust-explorer) ve arama penceresine (Alt+Boşluk) hemen uygulanır.

<table>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/normal.webp" alt="Normal"><br><b>Normal</b><br><sub>Windows 11 mavisi ve ekranın altında görev çubuğu</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/terminal.webp" alt="Terminal"><br><b>Terminal</b><br><sub>Siyah üzerine yeşil yazı, Consolas yazı tipi ve köşeli hatlar</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/dock.webp" alt="Floating dock"><br><b>Floating dock</b><br><sub>Ortada, uçları yuvarlatılmış bir çubuk. Pencereler büyütüldüğünde tüm ekranı kaplar. Çubuk kayarak gizlenir ve imleci alt kenara getirdiğinizde geri gelir.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/tiling.webp" alt="Tiling"><br><b>Tiling</b><br><sub>Üstte ince çubuk, kehribar vurgular ve Normal stilindeki yuvarlatılmış köşeler. “Pencereleri döşe” açık pencereleri yan yana dizer.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/road.webp" alt="White road"><br><b>White road</b><br><sub>Açık fildişi ve altın tonları. Çubuğun, panellerin ve rust-settings’in arka planında bazı kenarları altın çizgili, soluk üçgen desenleri bulunur.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/ruby.webp" alt="Ruby"><br><b>Ruby</b><br><sub>Koyu lal ve parlak yakut tonları. Çubuk ve panellerin arkasında yukarıdan aşağıya hafif parlak, yumuşak bir renk geçişi vardır.</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win98.webp" alt="Windows 98"><br><b>Windows 98</b> (BETA)<br><sub>Klasik gri, lacivert vurgular, köşeli hatlar ve Tahoma yazı tipi. Çubuk ve Gezgin’de üç boyutlu kabartma kenarlar.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win7.webp" alt="Windows 7"><br><b>Windows 7</b><br><sub>Aero benzeri cam efektli mavi ve beyaz yazı</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-light.webp" alt="Windows 11 Light"><br><b>Windows 11 Light</b><br><sub>Windows 11’in açık gri tonları ve mavi vurgular</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/win11-dark.webp" alt="Windows 11 Dark"><br><b>Windows 11 Dark</b><br><sub>Windows 11’in koyu gri tonları ve açık mavi vurgular</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/oxid.webp" alt="Oxid"><br><b>Oxid</b> (BETA, <a href="https://github.com/bloodyhill">@bloodyhill</a>)<br><sub>GPU ile çizilen Liquid Glass efektli çubuk ve paneller. Cam efekti kapatılabilir.</sub></td>
<td width="33%" valign="top"><img src="docs/screenshots/styles/sakura.webp" alt="Sakura"><br><b>Sakura</b><br><sub>Pembeden lilaya yumuşak geçişli soluk pembe</sub></td>
</tr>
<tr>
<td width="33%" valign="top"><img src="docs/screenshots/styles/lagoon.webp" alt="Lagün"><br><b>Lagün</b><br><sub>Yeşilden maviye geçişli koyu turkuaz</sub></td>
</tr>
</table>

<details>
<summary><b>Kayıtlı görünümler, tema dosyaları ve önizleme saydamlığı</b></summary>

Ayarlar penceresinden çubuğun konumunu (alt, üst, sol veya sağ), simge boyutunu ve otomatik gizlemeyi ayarlayabilirsiniz. Yan kenardaki çubukta yalnızca simgeler görünür ve paneller çubuğun yanında açılır. Win+Alt+T açık pencereleri döşer.

Görünümün Windows ile birlikte değişmesi için **Kayıtlı görünümler → Windows’u izle** bölümünde **Açık** ve **Koyu** modların her biri için bir görünüm seçin. Windows’ta uygulama ve sistem modları farklıysa WinRust **uygulama** modunu izler. **Sabit görünümü kullan** daha önce elle yapılandırdığınız ayarları geri getirir. Doğrudan tema seçmeniz veya görünüm uygulamanız da otomatik geçişi kapatır.

İsteğe bağlı `%ProgramData%\WinRust\windows-looks.txt` dosyası ayrı satırlarda `light=<kayıtlı görünüm adı>` ve `dark=<kayıtlı görünüm adı>` girdilerini içerir. Girdilerden biri eksikse veya bir görünüm silindiyse sabit görünüm kullanılır. Windows modunu değiştirmek kayıtlı görünümleri veya elle ayarlanan görünüm dosyalarını değiştirmez.

Stil seçimi `%ProgramData%\WinRust\style.txt` dosyasına kaydedilir.

Turkuaz tonlarında yüzen bir çubuk için [Mist Teal](assets/themes/mist-teal.txt) dosyasındaki iki satırı UTF-8 biçimindeki `%ProgramData%\WinRust\themes.txt` dosyasının sonuna ekleyin. **Çubuk ayarları → Kayıtlı görünümler** bölümünden **Mist Teal Light** veya **Mist Teal Dark** seçin.

[Resource colors](assets/themes/resource-colors.txt) aynı şekilde eklenen on görünüm daha sunar: **Resource Blue**, **Purple**, **Green**, **Amber** ve **Red**, her biri Light ve Dark olarak. Bilgisayarın her kaynağı için bir renk vardır: işlemci, bellek, disk, ağ ve GPU. Çubuğu, dosya yöneticisini, aramayı ve Not Defteri ile Hesap Makinesi gibi araçları renklendirirler; Görev Yöneticisi kendi renklerini korur. Kendi görünümünüz için bir satırı kopyalayıp adını ve `RRGGBB` değerlerini değiştirin.

Alt+Tab ve görev çubuğu pencere önizlemelerinin kenarlarını yarı saydam yapmak için çubuk ayarlarının saydamlık bölümünde **Saydam önizleme arka planı** seçeneğini açın. Pencere kartları, başlıklar ve canlı küçük resimler opak kalır. Bu seçenek varsayılan olarak kapalıdır ve **Çubuk opaklığı** ayarından bağımsızdır.

</details>

## Performans ölçümleri

Ölçümler tek bir bilgisayarda (Windows 11 IoT Enterprise 10.0.26300, RTX 4060 Laptop, NTFS) yapıldı. Sonuçlar performans farkının yaklaşık büyüklüğünü gösterir. Kontrollü laboratuvar ölçümleri değildir.

![Projenin karşılaştırma grafiği. Dosya aramada 185 kat, ZIP oluşturmada 64 kat, klasör açmada 7 kat hız ve yaklaşık sekizde bir kabuk belleği kullanımı.](docs/screenshots/benchmark.webp)

| Ölçüm | Windows | WinRust | Fark |
|---|---:|---:|---:|
| C: sürücüsünün tamamında dosya arama (`dir /s` ve rust-search) | 8.340 ms | 45 ms | **185×** |
| Klasör penceresi açma | 420 ms | 60 ms | **7×** |
| Kabuk belleği (explorer.exe ve dört kabuk işlemi) | 366 MB | 46 MB | **8×** |
| 5.000 dosyayı ZIP arşivine ekleme | 48,4 s | 0,75 s | **64×** |

Proje ekibinin özetine göre hız ve boyut testlerinde %61–99 iyileşme görüldü. Boştaki işlemci kullanımı ve tek bir büyük dosyanın kopyalanması benzer sonuç verdi.

> **Çevirmen notu.** Kaynaktaki özet tablo aramayı tüm C: sürücüsü üzerinden tanımlıyor. Ayrıntılı tabloda ise `dir /s` komutunun yalnızca bir klasörde çalıştırıldığı belirtiliyor. 185 katlık farkı değerlendirirken bu ayrımı dikkate alın.

<details>
<summary><b>Tüm ölçümler, testlerin sınırlamaları ve arka plan yükü</b></summary>

| Ölçüm | Windows | WinRust | Fark |
|---|---|---|---|
| Dosya arama (tek klasörde `dir /s`, tüm C: sürücüsünde rust-search) | 8.340 ms | 45 ms | **185×** · %99,5 daha hızlı |
| Aynı arama, `Get-ChildItem -Recurse` ile karşılaştırma | 16.200 – 28.600 ms | 45 ms | **360–636×** · %99,7–99,8 daha hızlı |
| Klasör penceresi açma (rust-explorer, 5 denemenin ortancası) | 420 ms | 60 ms | **7×** · %86 daha hızlı |
| Kabuk belleği (explorer.exe ile topbar + rust-explorer + rs-shell + reshell) | 366 MB | 46 MB | **8×** · %87 daha az |
| Arama dizini de dâhil (53 MB) | 366 MB | 99 MB | **3,7×** · %73 daha az |
| Dosya yöneticisinin çalıştırılabilir dosya boyutu (ZIP ve 7z dâhil) | 3.280 KB | 1.284 KB | **2,6×** · %61 daha küçük |
| Görev yöneticisinin çalıştırılabilir dosya boyutu | 5.791 KB | 1.186 KB | **4,9×** · %80 daha küçük |
| Çubuğun boştaki işlemci kullanımı (iyileştirme sonrası topbar, tek çekirdek yüzdesi) | %0,00–0,10 (explorer) | %0,05–0,10 | Explorer ile aynı düzeyde |
| 5.000 küçük dosya kopyalama, yaklaşık 160 MB (rust-explorer içinde Explorer’ın IFileOperation motoru ve yerleşik kopyalayıcı) | 16,3 s | 2,3 s | **7×** · %86 daha hızlı |
| Aynı yöntemle 1 GB’lık tek dosya kopyalama | 0,58 s | 0,60 s | eşit |
| Aynı 5.000 dosyayı ZIP’e ekleme (`Compress-Archive` ve rust-explorer’ın ZIP olarak sıkıştır komutu) | 48,4 s | 0,75 s | **64×** · %98 daha hızlı |

**Testlerin sınırları.** rs, bellekte 53 MB yer kaplayan hazır bir MFT dizininde arama yapar. `dir` ve PowerShell diski baştan tarar. Test sırasında explorer.exe pencereleriyle birlikte açık kaldığından bellek kazancı biraz yüksek görünür. Windows Search ve Windows’un kendi Görev Yöneticisi ile doğrudan karşılaştırma yapılmadı.

Kopyalama ve ZIP testleri (`cargo test -p rust-explorer --release bench -- --ignored`) yeni yazılmış verilerle birer kez çalıştırıldı. Her iki taraf da verileri bellek önbelleğinden okudu. WinRust her dosyayı ayrı bir çekirdekte sıkıştırdığından ZIP dosyası biraz daha büyük oldu (0,7 MB’a karşı 0,9 MB).

### Arka plan yükü

Aynı bilgisayarda sürekli çalışan programlar, v0.5.7’de olay tabanlı işleyişe geçilmeden önce ve sonra ölçüldü. Masaüstü 60 saniye boşta kaldığında kullanılan işlemci süresi (işlemin `TotalProcessorTime` değeri), özel bellek ve açık tanıtıcı sayısı kaydedildi. “Önce” sütunları değişiklikten hemen önce kurulu olan derlemeyi gösterir.

| Program | Boşta CPU önce | Boşta CPU sonra | Özel bellek önce | Sonra | Açık tanıtıcı önce | Sonra |
|---|---|---|---|---|---|---|
| topbar | 6,3 ms/s (bir çekirdeğin %0,63’ü) | 0,5 ms/s (%0,05) | 9,2 MB | 7,7 MB | 459 | 426 |
| rs-launcher (Alt+Boşluk, gizli) | 6,3 ms/s (%0,63) | 0 | 12,7 MB | 1,4 MB | 800 | 110 |
| rs-shell | 2,1 ms/s (%0,21) | 0 | 1,2 MB | 1,3 MB | 95 | 102 |
| rs (arama dizini hizmeti) | 0 | 0,26 ms/s | 59,6 MB | 56,7 MB | 70 | 70 |

Çubuk artık tüm pencereleri saniyede iki kez listelemek yerine pencere olaylarını izliyor. Arka planı bir kez çiziyor. rs-launcher iki saniyede bir tüm işlem listesini yenilemiyor. rs-shell artık reg.exe’yi başlatmıyor ve işlem listesinin anlık görüntülerini almıyor. Üstteki tabloda yer alan boşta işlemci kullanımı, bu değişikliklerden önce farklı bir yöntemle ölçüldü.

</details>

## Topluluk

[Discord topluluğunda](https://discord.gg/5H4r7kBsxP) diğer kullanıcılarla ve geliştiriciyle İngilizce veya Rusça sohbet edebilir, yardım alabilir, fikirlerinizi ve masaüstü düzeninizi paylaşabilirsiniz.

- **Hata mı buldunuz veya bir özellik mi istiyorsunuz?** [Yeni bir kayıt açın](https://github.com/HuhDept/WinRust/issues/new). Windows sürümünüzü ve kurulu eklentileri belirtin. Sorun kurulumla ilgiliyse `%ProgramData%\plugin-launcher\install.log` dosyasının son kısmını ekleyin. İngilizce veya Rusça yazabilirsiniz.
- **Çekme isteklerinizi bekliyoruz.** Her çekme isteği (PR) tek bir düzeltme veya özellik içermelidir. Kodu derleyip test edin (`cargo test --workspace`). Çok sayıda farklı değişikliği birleştiren büyük PR’lar incelemesi zor olduğundan kapatılır.
- **Çeviriler** kaynak kodda, `common/` içindeki `t!` ve `tf!` makrolarında yer alır. Yeni bir dili hem burada hem de her metinde tanımlamanız gerekir.

## Yıldız geçmişi

<p align="center">
  <a href="https://star-history.com/#HuhDept/WinRust&amp;Date">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date&amp;theme=dark">
      <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date">
      <img alt="HuhDept/WinRust yıldız geçmişi" src="https://api.star-history.com/svg?repos=HuhDept/WinRust&amp;type=Date" width="100%">
    </picture>
  </a>
</p>

## Katkıda bulunanlar

<p align="center">WinRust’ın geliştirilmesine katkıda bulunan herkese teşekkürler.</p>
<p align="center">
  <a href="https://github.com/HuhDept/WinRust/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=HuhDept/WinRust" alt="WinRust’a katkıda bulunanlar">
  </a>
</p>

## Geliştiriciler için

### Bileşenler nasıl birlikte çalışır?

```mermaid
flowchart LR
  installer["WinRust.exe<br/>plugin-launcher"]

  subgraph shell["Kabuk"]
    topbar["topbar"]
    reshell["ReShell"]
    explorer["rust-explorer"]
    rsshell["rs-shell"]
    search["rust-search"]
    launcher["rs-launcher"]
    oxid["oxid-settings"]
    spotify["view-bar-spotify"]
  end

  subgraph tools["Uygulamalar ve araçlar"]
    taskmgr["rtaskmgr-win32"]
    rsdu["rs-du"]
    wiztree["wiztree"]
    photoview["photoview"]
    wintools["wintools"]
    settings["rust-settings"]
    wallpaper["rs-wallpaper"]
    shortcuts["rust-shortcuts"]
  end

  installer --> topbar
  installer --> explorer
  installer --> search
  installer --> taskmgr
  installer --> wintools
  installer --> settings
  installer --> shortcuts
  installer --> wiztree
  installer --> photoview

  topbar --> reshell
  topbar --> rsdu
  topbar --> oxid
  topbar --> spotify
  explorer --> rsshell
  search --> launcher
  taskmgr --> rsdu
  settings --> wallpaper
```

Tüm bileşenler tek bir kurulum programına gömülür ve bağımlılık sırasına göre kurulur. Her eklenti değiştirdiği Windows ayarlarının önceki değerlerini kaydeder. Böylece kaldırma sırasında bu değerler geri yüklenebilir.

### Dizin yapısı

```text
src/            Kurulum programı (plugin-launcher.exe)
  main.rs         PLUGINS tablosu. Ad, metinler, kurma ve kaldırma işlevleri, simge
  install/        Her eklentinin yaptığı değişiklikler ve geri alma işlemleri (eklenti başına bir dosya)
  cli.rs, ui.rs   Komut satırı ve pencere. İkisi de aynı kurulum işlevlerini çağırır.
common/         winrust-common. Dil seçimi (t!/tf!, 15 dil), arayüz stilleri ve paletleri,
                reg.exe çıktı ayrıştırıcısı ve NTFS MFT okuyucusu
plugins/        Her eklentinin kaynak kodu ayrı bir Rust paketinde (crate)
ReShell/        topbar ile gelen reshell (masaüstü kısayolları ve topbar için kurtarma işlevi)
payload.txt     Kurulum programına gömülecek dosyalar ve derleme sonrası konumları
payload/        Derlenen çalıştırılabilir dosyalar (Git’e eklenmez)
scripts/        Derleme, güncelleme ve sürüm yayımlama betikleri
```

Proje tek bir Cargo çalışma alanında bulunur. Tek bir `Cargo.lock` vardır ve tüm çalıştırılabilir dosyalar `target\release` altında yer alır. `plugins/rust-search`, `panic = "unwind"` gerektirdiği için ayrı derlenir. Ayrıntılar `Cargo.toml` dosyasındadır.

### Dil ekleme

`t!("русский", "english", ja: "日本語", pt: "português", zh: "中文", ko: "한국어", uk: "українська")` ve `tf!(…)` metni geçerli dilde döndürür. Rusça ve İngilizce zorunludur. Diğer diller isteğe bağlıdır (`ja:`, `pt:`, `zh:`, `cs:`, `es:`, `de:`, `fr:`, `tr:`, `tw:`, `ko:`, `uk:`, `it:`). Çeviri eksikse İngilizce metin gösterilir. Diller `common/src/i18n.rs` dosyasındaki `Lang` enum türünde tanımlanır.

### Derleme

Windows x64, MSVC araç zinciri ve Rust’ın kararlı sürümü (1.95 veya üzeri) gerekir. Açık bir kurulum programı varsa önce kapatın.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Tüm eklentileri içeren `target\release\plugin-launcher.exe` oluşturulur. Testler için `cargo test --workspace` ve `plugins\rust-search` dizininde `cargo test` çalıştırın. CI her gönderimde x64 ve ARM64 için aynı işlemleri yapar (`.github/workflows/build.yml`).

| Betik | İşlev |
|---|---|
| `build-all.ps1` | Eklentileri derler, `payload\` dizinine yerleştirir ve kurulum programını derler. |
| `build-plugins.ps1` | Yalnızca eklentileri derleyip `payload\` dizinine yerleştirir. Kurulum programını yeniden derlemez. |
| `update-plugin.ps1 <plugin>` | Kurulum programını yeniden derlemeden kurulu bir eklentiyi derleyip yeniden kurar. UAC üzerinden yönetici yetkisi ister. |
| `user-mode.ps1`, `dev-update.ps1` | Geliştirici modunda topbar, rust-explorer, rs-shell ve reshell’i Explorer açıkken `%LOCALAPPDATA%` üzerinden çalıştırır. Yönetici yetkisi olmadan değiştirmenizi sağlar. |
| `check.ps1` | Üç projenin de Clippy denetimlerini ve testlerini çalıştırır. Kodlama ajanlarına yönelik notlar [AGENTS.md](AGENTS.md) dosyasındadır. |
| `bench.ps1` | Arama ve Görev Yöneticisi performansını ölçer. |
| `publish.ps1`, `release.ps1` | Değişiklikleri kaydedip uzak depoya gönderir ve `WinRust.exe` içeren GitHub sürümünü yayımlar. |

### Komut satırı

Komutları **yönetici yetkisiyle** açılmış bir terminalde çalıştırın.

```text
plugin-launcher list
plugin-launcher install <plugin>... --yes
plugin-launcher install <plugin>...|all --dry-run --json
plugin-launcher update <plugin>|all
plugin-launcher uninstall <plugin>
plugin-launcher rollback --yes
plugin-launcher try [minutes]
plugin-launcher autoupdate
```

- `install` bir veya daha fazla eklenti adı alır. Varsayılan bileşenler için `all` kullanın. Normal kurulumda `--yes` olmadan yalnızca uyarılar yazdırılır.
- `update`, Cargo ile oluşturulan `target\release` derlemesinde `payload\` dizininden yeniden kurulum yapar.
- `rollback --yes` bütün bileşenleri kaldırır.
- `try` çubuğu geçici klasörden varsayılan olarak 15 dakika çalıştırıp eski düzene döner.
- `autoupdate`, `WinRust-update` görevinin yaptığı güncelleme denetimini hemen bir kez çalıştırır.

Kurulumdan önce `plugin-launcher install rust-explorer topbar --dry-run --json` komutunu çalıştırın. Standart çıktıya `components` dizisi içeren tek bir JSON nesnesi yazılır. Her girdide 1’den başlayan sıra numarası (`order`), ad (`name`) ve uyarı (`warning`) bulunur. Örneğin `topbar` komutta ikinci sırada olsa bile listede `rust-explorer` bileşeninden önce görünür. `install` seçilen bileşenleri bu sırayla işler. Gerçek kurulumda zaten kurulu olanlar atlanır. Önizleme, kurulum programının dili dâhil hiçbir ayarı veya dosyayı değiştirmez. `--dry-run` ve `--json` seçeneklerini birlikte kullanın. Bu komuta `--yes` veya `--lang` eklemeyin.

Yeni bir toplu kuruluma `rust-explorer` eklemek için `plugin-launcher install all rust-explorer --yes` çalıştırın. `topbar` zaten kuruluysa `rust-explorer` tek başına kurulabilir.

Aynı komutta verilen eklentiler tablo sırasıyla kurulur (önce topbar, sonra rust-explorer). Birinin başarısız olması diğerlerini durdurmaz. Çıkış kodu `0` başarı, `1` en az bir eklentide hata, `2` geçersiz parametre veya eksik `--yes` anlamına gelir. Parametre verilmezse pencere açılır. Kurulum günlüğü `%ProgramData%\plugin-launcher\install.log` dosyasındadır.

### Windows masaüstüyle uyumluluk

Windows Gezgini’nin masaüstüne ihtiyaç duyan duvar kâğıdı uygulamaları ve masaüstü düzenleyicileri için [Windows masaüstü modu](docs/native-desktop.md) isteğe bağlı olarak açılabilir. WinRust görev çubuğu ve araçları çalışmaya devam ederken masaüstü simgelerini ve menülerini Windows yönetir.

### Eklenti ekleme

1. `plugins/<name>` içinde bir Rust paketi oluşturun. Kök dizindeki `Cargo.toml` dosyasında `members` listesine ekleyin.
2. `payload.txt` dosyasına bir satır ekleyin.
3. Kurma ve kaldırma işlevlerini `src/install/<name>.rs` içinde tanımlayın. `src/install/mod.rs` dosyasına bir `mod` satırı ekleyin. Kaldırma sırasında geri yükleyebilmek için herhangi bir değişiklikten önce özgün değerleri kaydedin.
4. `src/main.rs` içindeki `PLUGINS` tablosuna bir girdi ekleyin. Pencere, pencere yüksekliği ve komut satırı otomatik olarak güncellenir.

## WinRust Mağazası

WinRust proje verilerini saklamaz. Her proje kendi `winrust.toml` dosyasını, medya içeriklerini ve indirilebilir dosyalarını sağlar. WinRust yalnızca onaylanmış projelerin dizinini ve dosya özetlerini tutar. Onaylar belirli bir Git kaydına (commit) ve görselleri de kapsayan SHA-256 özetine bağlanır. Kurulum her zaman kullanıcı hesabı düzeyinde, yönetici yetkisi olmadan yapılır. [Teknik belirtime](docs/store.md) ve [örnek bildirim dosyasına](docs/examples/winrust.toml) bakabilirsiniz.

## Lisans

Seçiminize göre [MIT](LICENSE-MIT) veya [Apache-2.0](LICENSE-APACHE) lisansı geçerlidir.

---

Rust ile geliştirildi · [Discord](https://discord.gg/5H4r7kBsxP) · [Hata bildir](https://github.com/HuhDept/WinRust/issues/new) · WinRust işinize yaradıysa depoya yıldız verebilirsiniz.

[İngilizce kaynak metin](README.md)
