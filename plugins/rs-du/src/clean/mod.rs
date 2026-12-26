// Cleaner for ordinary users: every item says what it is, how risky it is and how it goes away.
// Safe/Rebuild items regenerate on their own and are picked by default; Ask items (old files, recycle bin, Windows.old)
// are only removed when chosen. Files go to a per-drive quarantine for 30 days (`--restore`, `--purge`).
// The component store and the hibernation file are Windows' own: DISM and powercfg shrink them, no file is touched here.
// shortcuts: Windows.old/SoftwareDistribution may need ownership rights (reported as "partly kept");
// leftovers of uninstalled programs in AppData are not detected; no restore point is created (quarantine instead).
use crate::*;
use std::{cmp::Reverse, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::System::Console::{ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE, SetConsoleMode};

pub(super) const QUAR_DAYS: u64 = 30;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Risk { Safe, Rebuild, Ask }
#[derive(Clone, Copy, PartialEq, Eq)]
enum How { Wipe, Remove, Quarantine, Components, Hibernation }

struct Item { risk: Risk, how: How, label: String, note: &'static str, paths: Vec<PathBuf>, bytes: u64, min_age: Duration }

pub(super) fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// The known places. Paths that do not exist are dropped later, so rules for software you do not have cost nothing.
fn rules() -> Vec<Item> {
    let var = |k: &str| env::var_os(k).map(PathBuf::from);
    let (local, roam, home, win, pdata) = (var("LOCALAPPDATA"), var("APPDATA"), var("USERPROFILE"), var("SystemRoot"), var("ProgramData"));
    let at = |b: &Option<PathBuf>, rel: &[&str]| -> Vec<PathBuf> { b.iter().flat_map(|b| rel.iter().map(move |r| b.join(r))).collect() };
    let mut v: Vec<Item> = vec![];
    let mut add = |risk, label: &str, note, paths: Vec<PathBuf>| v.push(Item { risk, how: How::Wipe, label: label.into(), note, paths, bytes: 0, min_age: Duration::ZERO });

    add(Risk::Safe, t!("Временные файлы", "Temporary files", ar: "الملفات المؤقتة", ja: "一時ファイル", pt: "Arquivos temporários", zh: "临时文件", es: "Archivos temporales", de: "Temporäre Dateien", fr: "Fichiers temporaires", tr: "Geçici dosyalar", tw: "暫存檔", uk: "Тимчасові файли", pl: "Pliki tymczasowe"), t!("Мусор от программ и установщиков. Программы создадут нужное заново.", "Junk left by programs and installers. Programs will recreate what they need.", ar: "مخلّفات تركتها البرامج والمثبّتات. ستعيد البرامج إنشاء ما تحتاجه.", ja: "プログラムやインストーラーが残した不要ファイルです。必要なものはプログラムが再作成します。", pt: "Lixo deixado por programas e instaladores. Os programas recriam o que precisarem.", zh: "程序和安装程序留下的垃圾文件。程序会重新创建所需内容。", es: "Restos que dejan los programas y los instaladores. Los programas vuelven a crear lo que necesitan.", de: "Überreste von Programmen und Installationsprogrammen. Programme erstellen bei Bedarf neu, was sie brauchen.", fr: "Fichiers inutiles laissés par les programmes et les installeurs. Les programmes recréeront ce dont ils ont besoin.", tr: "Programların ve kurucuların bıraktığı kalıntılar. Gerekeni yeniden oluştururlar.", tw: "程式與安裝程式留下的垃圾檔案。程式需要時會自行重新建立。", uk: "Залишки від програм та інсталяторів. Програми створять потрібне знову.", pl: "Śmieci pozostawione przez programy i instalatory. Programy odtworzą to, czego potrzebują."),
        [var("TEMP").into_iter().collect::<Vec<_>>(), at(&win, &["Temp"])].concat());
    add(Risk::Safe, t!("Отчёты об ошибках и дампы падений", "Error reports and crash dumps", ar: "تقارير الأخطاء وملفات تفريغ الأعطال", ja: "エラーレポートとクラッシュダンプ", pt: "Relatórios de erros e despejos de falhas", zh: "错误报告和崩溃转储", es: "Informes de errores y volcados de bloqueo", de: "Fehlerberichte und Absturzabbilder", fr: "Rapports d’erreurs et vidages sur incident", tr: "Hata raporları ve çökme dökümleri", tw: "錯誤報告與損毀傾印", uk: "Звіти про помилки та дампи збоїв", pl: "Raporty o błędach i zrzuty awaryjne"), t!("Данные о сбоях программ для разработчиков. Вам они не нужны.", "Program crash data for developers. You do not need it.", ar: "بيانات أعطال البرامج للمطوّرين. لا تحتاجها.", ja: "開発者向けのプログラムのクラッシュデータです。通常は不要です。", pt: "Dados de falhas de programas para desenvolvedores. Você não precisa deles.", zh: "供开发者使用的程序崩溃数据。你不需要它。", es: "Datos de bloqueos de programas para sus desarrolladores. No los necesitas.", de: "Absturzdaten von Programmen für Entwickler. Sie brauchen sie nicht.", fr: "Données de plantage des programmes destinées aux développeurs. Vous n’en avez pas besoin.", tr: "Geliştiriciler için program çökme verileri. Bunlara ihtiyacın yok.", tw: "供開發人員使用的程式當機資料。您不需要這些檔案。", uk: "Дані про збої програм для розробників. Вам вони не потрібні.", pl: "Dane o awariach programów dla programistów. Nie są Ci potrzebne."),
        [at(&pdata, &["Microsoft/Windows/WER/ReportArchive", "Microsoft/Windows/WER/ReportQueue"]), at(&local, &["CrashDumps"]), at(&win, &["Minidump"])].concat());
    add(Risk::Safe, t!("Кеш обновлений Windows", "Windows Update cache", ar: "ذاكرة Windows Update المؤقتة", ja: "Windows Update のキャッシュ", pt: "Cache do Windows Update", zh: "Windows 更新缓存", es: "Caché de Windows Update", de: "Windows-Update-Cache", fr: "Cache de Windows Update", tr: "Windows Update önbelleği", tw: "Windows Update 快取", uk: "Кеш оновлень Windows", pl: "Pamięć podręczna Windows Update"), t!("Уже установленные обновления. Что понадобится, Windows скачает заново.", "Updates that are already installed. Windows re-downloads what it needs.", ar: "التحديثات المثبّتة بالفعل. يعيد Windows تنزيل ما يحتاجه.", ja: "インストール済みの更新プログラムです。必要なものは Windows が再ダウンロードします。", pt: "Atualizações já instaladas. O Windows baixa de novo o que precisar.", zh: "已安装的更新。Windows 会重新下载所需内容。", es: "Actualizaciones que ya están instaladas. Windows vuelve a descargar lo que necesite.", de: "Bereits installierte Updates. Was benötigt wird, lädt Windows erneut herunter.", fr: "Mises à jour déjà installées. Windows retéléchargera ce dont il a besoin.", tr: "Zaten yüklenmiş güncellemeler. Gerekeni Windows yeniden indirir.", tw: "已安裝的更新。Windows 需要時會重新下載。", uk: "Уже встановлені оновлення. Усе потрібне Windows завантажить повторно.", pl: "Aktualizacje, które są już zainstalowane. Windows pobierze ponownie to, czego potrzebuje."),
        at(&win, &["SoftwareDistribution/Download", "ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache"]));
    add(Risk::Safe, t!("Кеш интернета Windows", "Windows internet cache", ar: "ذاكرة Windows المؤقتة للإنترنت", ja: "Windows のインターネット キャッシュ", pt: "Cache de internet do Windows", zh: "Windows 互联网缓存", es: "Caché de internet de Windows", de: "Windows-Internet-Cache", fr: "Cache Internet de Windows", tr: "Windows internet önbelleği", tw: "Windows 網際網路快取", uk: "Кеш інтернету Windows", pl: "Internetowa pamięć podręczna Windows"), t!("Временные копии страниц и картинок для системных программ.", "Temporary copies of pages and images for system programs.", ar: "نسخ مؤقتة من الصفحات والصور لبرامج النظام.", ja: "システム プログラム用のページと画像の一時コピーです。", pt: "Cópias temporárias de páginas e imagens para programas do sistema.", zh: "系统程序使用的页面和图片临时副本。", es: "Copias temporales de páginas e imágenes para programas del sistema.", de: "Temporäre Kopien von Seiten und Bildern für Systemprogramme.", fr: "Copies temporaires de pages et d’images utilisées par les programmes système.", tr: "Sistem programları için sayfa ve resimlerin geçici kopyaları.", tw: "系統程式使用的網頁與圖片暫存複本。", uk: "Тимчасові копії сторінок і зображень для системних програм.", pl: "Tymczasowe kopie stron i obrazów dla programów systemowych."), at(&local, &["Microsoft/Windows/INetCache"]));

    // Temp and INetCache hold unsaved mail attachments, archive extractions and running installers: leave recent ones.
    for i in v.iter_mut().filter(|i| i.paths.iter().any(|p| p.ends_with("Temp") || p.ends_with("INetCache"))) { i.min_age = Duration::from_secs(2 * 86400); }
    let mut add = |risk, label: &str, note, paths: Vec<PathBuf>| v.push(Item { risk, how: How::Wipe, label: label.into(), note, paths, bytes: 0, min_age: Duration::ZERO });

    let web = t!("Копии страниц и картинок. Сайты первый раз откроются чуть медленнее. Пароли, закладки и история не затрагиваются.", "Copies of pages and images. Sites open a little slower the first time. Passwords, bookmarks and history are not touched.", ar: "نسخ من الصفحات والصور. تفتح المواقع أبطأ قليلًا في المرة الأولى. لا تُمسّ كلمات المرور ولا الإشارات المرجعية ولا السجل.", ja: "ページと画像のコピーです。初回はサイトの表示が少し遅くなります。パスワード、ブックマーク、履歴は削除されません。", pt: "Cópias de páginas e imagens. Os sites abrem um pouco mais devagar na primeira vez. Senhas, favoritos e histórico não são afetados.", zh: "页面和图片的副本。网站首次打开会稍慢。密码、书签和历史记录不受影响。", es: "Copias de páginas e imágenes. Los sitios abren un poco más lento la primera vez. No se tocan las contraseñas, los marcadores ni el historial.", de: "Kopien von Seiten und Bildern. Websites öffnen sich beim ersten Mal etwas langsamer. Kennwörter, Lesezeichen und Verlauf bleiben unberührt.", fr: "Copies de pages et d’images. Les sites s’ouvrent un peu plus lentement la première fois. Les mots de passe, favoris et historique ne sont pas modifiés.", tr: "Sayfa ve resim kopyaları. Siteler ilk açılışta biraz yavaş olabilir. Parolalar, yer imleri ve geçmiş korunur.", tw: "網頁與圖片的複本。網站首次開啟會稍微變慢。密碼、書籤與瀏覽歷程記錄不受影響。", uk: "Копії сторінок і зображень. Сайти вперше відкриються трохи повільніше. Паролі, закладки та історія не зачіпаються.", pl: "Kopie stron i obrazów. Strony za pierwszym razem otworzą się nieco wolniej. Hasła, zakładki i historia pozostają nienaruszone.");
    for (name, rel) in [("Google Chrome", "Google/Chrome/User Data"), ("Microsoft Edge", "Microsoft/Edge/User Data"), (t!("Яндекс Браузер", "Yandex Browser", ar: "Yandex Browser", ja: "Yandex ブラウザー", pt: "Yandex Browser", zh: "Yandex 浏览器", es: "Yandex Browser", fr: "Navigateur Yandex", tw: "Yandex 瀏覽器", uk: "Яндекс Браузер", pl: "Yandex Browser"), "Yandex/YandexBrowser/User Data"), ("Brave", "BraveSoftware/Brave-Browser/User Data")] {
        let base = local.as_ref().map(|l| l.join(rel)).unwrap_or_default();
        let ps = subdirs(&base, |n| n == "Default" || n.starts_with("Profile ")).into_iter()
            .flat_map(|p| ["Cache/Cache_Data", "Code Cache", "GPUCache", "Service Worker/CacheStorage"].map(|c| p.join(c))).collect();
        add(Risk::Rebuild, name, web, if base.as_os_str().is_empty() { vec![] } else { ps });
    }
    let ff = local.as_ref().map(|l| l.join("Mozilla/Firefox/Profiles")).unwrap_or_default();
    add(Risk::Rebuild, "Firefox", web, if ff.as_os_str().is_empty() { vec![] } else { subdirs(&ff, |_| true).into_iter().map(|p| p.join("cache2")).collect() });
    add(Risk::Rebuild, t!("Telegram: кеш медиа", "Telegram: media cache", ar: "Telegram: ذاكرة الوسائط المؤقتة", ja: "Telegram: メディア キャッシュ", pt: "Telegram: cache de mídia", zh: "Telegram：媒体缓存", es: "Telegram: caché multimedia", de: "Telegram: Medien-Cache", fr: "Telegram : cache des médias", tr: "Telegram: medya önbelleği", tw: "Telegram：媒體快取", uk: "Telegram: кеш медіа", pl: "Telegram: pamięć podręczna multimediów"), t!("Картинки и видео из чатов. Скачаются снова, когда откроете чат.", "Pictures and videos from chats. They download again when you open a chat.", ar: "الصور ومقاطع الفيديو من المحادثات. تُنزّل مجددًا عند فتح محادثة.", ja: "チャットの画像と動画です。チャットを開くと再ダウンロードされます。", pt: "Fotos e vídeos dos chats. Eles são baixados de novo ao abrir um chat.", zh: "聊天中的图片和视频。打开聊天时会重新下载。", es: "Fotos y videos de los chats. Se vuelven a descargar al abrir un chat.", de: "Bilder und Videos aus Chats. Sie werden erneut heruntergeladen, wenn Sie einen Chat öffnen.", fr: "Images et vidéos des discussions. Elles seront retéléchargées à l’ouverture d’une discussion.", tr: "Sohbetlerdeki resim ve videolar. Sohbeti açınca yeniden indirilir.", tw: "聊天中的圖片與影片。開啟聊天室時會重新下載。", uk: "Зображення та відео з чатів. Завантажаться знову, коли відкриєте чат.", pl: "Zdjęcia i filmy z czatów. Pobiorą się ponownie po otwarciu czatu."), at(&roam, &["Telegram Desktop/tdata/user_data/media_cache", "Telegram Desktop/tdata/user_data/cache"]));
    add(Risk::Rebuild, "Discord", t!("Кеш картинок и интерфейса. Создастся заново.", "Image and UI cache. It will be recreated.", ar: "ذاكرة الصور وواجهة المستخدم المؤقتة. سيُعاد إنشاؤها.", ja: "画像と UI のキャッシュです。再作成されます。", pt: "Cache de imagens e da interface. Será recriado.", zh: "图片和界面缓存。会自动重建。", es: "Caché de imágenes y de la interfaz. Se volverá a crear.", de: "Bild- und Oberflächen-Cache. Er wird neu erstellt.", fr: "Cache des images et de l’interface. Il sera recréé.", tr: "Resim ve arayüz önbelleği. Yeniden oluşturulur.", tw: "圖片與介面快取。系統會自動重建。", uk: "Кеш зображень та інтерфейсу. Створиться заново.", pl: "Pamięć podręczna obrazów i interfejsu. Zostanie odtworzona."), at(&roam, &["discord/Cache", "discord/Code Cache", "discord/GPUCache"]));
    add(Risk::Rebuild, "Microsoft Teams", t!("Кеш интерфейса и вложений. Создастся заново.", "UI and attachment cache. It will be recreated.", ar: "ذاكرة واجهة المستخدم والمرفقات المؤقتة. سيُعاد إنشاؤها.", ja: "UI と添付ファイルのキャッシュです。再作成されます。", pt: "Cache da interface e de anexos. Será recriado.", zh: "界面和附件缓存。会自动重建。", es: "Caché de la interfaz y de los adjuntos. Se volverá a crear.", de: "Oberflächen- und Anhangs-Cache. Er wird neu erstellt.", fr: "Cache de l’interface et des pièces jointes. Il sera recréé.", tr: "Arayüz ve ek önbelleği. Yeniden oluşturulur.", tw: "介面與附件快取。系統會自動重建。", uk: "Кеш інтерфейсу та вкладень. Створиться заново.", pl: "Pamięć podręczna interfejsu i załączników. Zostanie odtworzona."), at(&roam, &["Microsoft/Teams/Cache", "Microsoft/Teams/blob_storage", "Microsoft/Teams/GPUCache", "Microsoft/Teams/tmp"]));
    add(Risk::Rebuild, "Visual Studio Code", t!("Кеш редактора. Создастся заново.", "Editor cache. It will be recreated.", ar: "ذاكرة المحرّر المؤقتة. سيُعاد إنشاؤها.", ja: "エディターのキャッシュです。再作成されます。", pt: "Cache do editor. Será recriado.", zh: "编辑器缓存。会自动重建。", es: "Caché del editor. Se volverá a crear.", de: "Editor-Cache. Er wird neu erstellt.", fr: "Cache de l’éditeur. Il sera recréé.", tr: "Editör önbelleği. Yeniden oluşturulur.", tw: "編輯器快取。系統會自動重建。", uk: "Кеш редактора. Створиться заново.", pl: "Pamięć podręczna edytora. Zostanie odtworzona."), at(&roam, &["Code/Cache", "Code/CachedData", "Code/GPUCache", "Code/Code Cache"]));
    add(Risk::Rebuild, t!("Кеш шейдеров видеокарты (NVIDIA, AMD, DirectX)", "GPU shader cache (NVIDIA, AMD, DirectX)", ar: "ذاكرة تظليل GPU المؤقتة (NVIDIA, AMD, DirectX)", ja: "GPU シェーダー キャッシュ (NVIDIA、AMD、DirectX)", pt: "Cache de shaders da GPU (NVIDIA, AMD, DirectX)", zh: "GPU 着色器缓存（NVIDIA、AMD、DirectX）", es: "Caché de sombreadores de la GPU (NVIDIA, AMD, DirectX)", de: "GPU-Shader-Cache (NVIDIA, AMD, DirectX)", fr: "Cache des nuanceurs GPU (NVIDIA, AMD, DirectX)", tr: "GPU shader önbelleği (NVIDIA, AMD, DirectX)", tw: "GPU 著色器快取（NVIDIA、AMD、DirectX）", uk: "Кеш шейдерів відеокарти (NVIDIA, AMD, DirectX)", pl: "Pamięć podręczna shaderów GPU (NVIDIA, AMD, DirectX)"), t!("Игры пересоберут его сами, первый запуск игры может чуть подтормаживать.", "Games rebuild it themselves, the first launch of a game may stutter a little.", ar: "تعيد الألعاب بناءها بنفسها، وقد يتقطّع أول تشغيل للعبة قليلًا.", ja: "ゲームが自動的に再構築します。ゲームの初回起動時に少しカクつくことがあります。", pt: "Os jogos o recriam sozinhos; a primeira abertura de um jogo pode engasgar um pouco.", zh: "游戏会自行重建，首次启动游戏时可能略有卡顿。", es: "Los juegos la reconstruyen solos; el primer inicio de un juego puede dar algunos tirones.", de: "Spiele bauen ihn selbst neu auf, der erste Start eines Spiels kann etwas ruckeln.", fr: "Les jeux le reconstruisent eux-mêmes ; leur premier démarrage peut être légèrement saccadé.", tr: "Oyunlar bunu yeniden oluşturur; ilk açılışta kısa takılmalar olabilir.", tw: "遊戲會自行重建，首次啟動遊戲時可能會稍微頓一下。", uk: "Ігри перезберуть його самі, перший запуск гри може трохи пригальмовувати.", pl: "Gry same ją odbudują; pierwsze uruchomienie gry może się lekko przycinać."),
        at(&local, &["NVIDIA/DXCache", "NVIDIA/GLCache", "D3DSCache", "AMD/DxCache", "AMD/DxcCache"]));
    add(Risk::Rebuild, t!("Steam: кеш браузера", "Steam: browser cache", ar: "Steam: ذاكرة المتصفح المؤقتة", ja: "Steam: ブラウザー キャッシュ", pt: "Steam: cache do navegador", zh: "Steam：浏览器缓存", es: "Steam: caché del navegador", de: "Steam: Browser-Cache", fr: "Steam : cache du navigateur", tr: "Steam: tarayıcı önbelleği", tw: "Steam：瀏覽器快取", uk: "Steam: кеш браузера", pl: "Steam: pamięć podręczna przeglądarki"), t!("Кеш встроенного браузера Steam. Игры не затрагиваются.", "Cache of Steam's built-in browser. Games are not touched.", ar: "ذاكرة التخزين المؤقت لمتصفح Steam المدمج. لا تُمسّ الألعاب.", ja: "Steam 内蔵ブラウザーのキャッシュです。ゲームには影響しません。", pt: "Cache do navegador integrado do Steam. Os jogos não são afetados.", zh: "Steam 内置浏览器的缓存。不会影响游戏。", es: "Caché del navegador integrado de Steam. No se tocan los juegos.", de: "Cache des in Steam eingebauten Browsers. Spiele bleiben unberührt.", fr: "Cache du navigateur intégré à Steam. Les jeux ne sont pas concernés.", tr: "Steam'in yerleşik tarayıcısının önbelleği. Oyunlara dokunulmaz.", tw: "Steam 內建瀏覽器的快取。不會影響遊戲檔案。", uk: "Кеш вбудованого браузера Steam. Ігри не зачіпаються.", pl: "Pamięć podręczna wbudowanej przeglądarki Steam. Gry pozostają nienaruszone."), at(&local, &["Steam/htmlcache"]));
    add(Risk::Rebuild, t!("Кеши программистов (cargo, npm, pip, NuGet)", "Developer caches (cargo, npm, pip, NuGet)", ar: "ذاكرات المطوّرين المؤقتة (cargo, npm, pip, NuGet)", ja: "開発者向けキャッシュ (cargo、npm、pip、NuGet)", pt: "Caches de desenvolvedor (cargo, npm, pip, NuGet)", zh: "开发者缓存（cargo、npm、pip、NuGet）", es: "Cachés de desarrollo (cargo, npm, pip, NuGet)", de: "Entwickler-Caches (cargo, npm, pip, NuGet)", fr: "Caches de développement (cargo, npm, pip, NuGet)", tr: "Geliştirici önbellekleri (cargo, npm, pip, NuGet)", tw: "開發人員快取（cargo、npm、pip、NuGet）", uk: "Кеші розробників (cargo, npm, pip, NuGet)", pl: "Pamięci podręczne programistów (cargo, npm, pip, NuGet)"), t!("Скачанные пакеты. Загрузятся снова при следующей сборке.", "Downloaded packages. They download again on the next build.", ar: "الحزم المنزّلة. تُنزّل مجددًا عند البناء التالي.", ja: "ダウンロード済みのパッケージです。次回のビルドで再ダウンロードされます。", pt: "Pacotes baixados. Eles são baixados de novo na próxima compilação.", zh: "已下载的软件包。下次构建时会重新下载。", es: "Paquetes descargados. Se vuelven a descargar en la próxima compilación.", de: "Heruntergeladene Pakete. Sie werden beim nächsten Build erneut heruntergeladen.", fr: "Paquets téléchargés. Ils seront téléchargés à nouveau à la prochaine compilation.", tr: "İndirilen paketler. Sonraki derlemede yeniden indirilir.", tw: "已下載的套件。下次建置時會重新下載。", uk: "Завантажені пакети. Завантажаться знову під час наступної збірки.", pl: "Pobrane pakiety. Pobiorą się ponownie przy następnej kompilacji."),
        [at(&home, &[".cargo/registry/cache", ".cargo/registry/src"]), at(&local, &["npm-cache", "pip/cache", "NuGet/v3-cache"]), at(&roam, &["npm-cache"])].concat());
    if let Some(w) = win.as_ref().and_then(|w| w.parent()) {
        v.push(Item { risk: Risk::Ask, how: How::Remove, label: t!("Windows.old (прежняя версия Windows)", "Windows.old (previous Windows version)", ar: "Windows.old (إصدار Windows السابق)", ja: "Windows.old (以前の Windows)", pt: "Windows.old (versão anterior do Windows)", zh: "Windows.old（以前的 Windows 版本）", es: "Windows.old (versión anterior de Windows)", de: "Windows.old (vorherige Windows-Version)", fr: "Windows.old (version précédente de Windows)", tr: "Windows.old (önceki Windows sürümü)", tw: "Windows.old（舊版 Windows）", uk: "Windows.old (попередня версія Windows)", pl: "Windows.old (poprzednia wersja Windows)").into(),
            note: t!("Нужна только для отката на старую Windows.", "Only needed to roll back to the old Windows.", ar: "لا يلزم إلا للرجوع إلى Windows القديم.", ja: "以前の Windows に戻すときにのみ必要です。", pt: "Necessário apenas para voltar ao Windows anterior.", zh: "仅在回滚到旧版 Windows 时才需要。", es: "Solo hace falta para volver al Windows anterior.", de: "Wird nur zum Zurücksetzen auf das alte Windows benötigt.", fr: "Nécessaire uniquement pour restaurer l’ancienne version de Windows.", tr: "Yalnızca eski Windows sürümüne dönmek için gerekli.", tw: "僅在回復至舊版 Windows 時需要。", uk: "Потрібна лише для відкату до старої Windows.", pl: "Potrzebne tylko do powrotu do starej wersji Windows."), paths: vec![w.join("Windows.old")], bytes: 0, min_age: Duration::ZERO });
    }
    v
}

/// Project build dirs: target next to Cargo.toml, node_modules next to package.json (outermost only, never inside apps).
fn projects(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char) -> Vec<(PathBuf, u64)> {
    let is_cand = |r: &Rec| r.dir && (r.name.eq_ignore_ascii_case("target") || r.name.eq_ignore_ascii_case("node_modules"));
    let parents: HashSet<u32> = recs.values().filter(|r| is_cand(r)).map(|r| r.parent).collect();
    let marks: HashSet<(u32, String)> = recs.values().filter(|r| !r.dir && parents.contains(&r.parent) && (r.name.eq_ignore_ascii_case("Cargo.toml") || r.name.eq_ignore_ascii_case("package.json"))).map(|r| (r.parent, r.name.to_ascii_lowercase())).collect();
    let ok = |r: &Rec| marks.contains(&(r.parent, if r.name.eq_ignore_ascii_case("target") { "cargo.toml" } else { "package.json" }.into()));
    let cands: HashSet<u32> = recs.iter().filter(|(_, r)| is_cand(r) && ok(r)).map(|(&i, _)| i).collect();
    let mut out = vec![];
    for &id in &cands {
        let (mut p, mut nested) = (recs[&id].parent, false);
        for _ in 0..128 { if cands.contains(&p) { nested = true; break; }
            if p == ROOT { break; } p = match recs.get(&p) { Some(x) => x.parent, None => break }; }
        if nested { continue; }
        let path = path_of(recs, id, drive).0;
        // installed apps ship their own node_modules (VS Code, Discord, Node, Unity...): deleting those breaks them
        let low = path.to_lowercase();
        if low.contains("\\appdata\\") || low[3..].starts_with("program files") || low[3..].starts_with("windows") { continue; }
        let p = PathBuf::from(path);
        if !idle(&p, 30) { continue; } // still being built or installed into: somebody is working here
        out.push((p, tot.get(&id).copied().unwrap_or(0)));
    }
    out
}

/// Old installers and archives lying in Downloads (top level only).
fn old_downloads(drive: char) -> Option<Item> {
    const EXT: [&str; 7] = ["exe", "msi", "msix", "iso", "zip", "rar", "7z"];
    let dl = Some(PathBuf::from(winrust_common::launch::downloads_dir())).filter(|p| on_drive(p, drive))?;
    let paths: Vec<PathBuf> = fs::read_dir(&dl).ok()?.flatten().filter(|e| {
        let p = e.path();
        e.metadata().is_ok_and(|m| m.is_file() && quiet_for(&m, 90)) && p.extension().is_some_and(|x| EXT.contains(&x.to_string_lossy().to_lowercase().as_str()))
    }).map(|e| e.path()).collect();
    Some(Item { risk: Risk::Ask, how: How::Quarantine, label: tf!("Старые установщики и архивы в «Загрузках» ({} шт., старше 90 дней)", "Old installers and archives in Downloads ({} items, older than 90 days)", ar: "المثبّتات والأرشيفات القديمة في التنزيلات ({} عنصر، أقدم من 90 يومًا)", ja: "ダウンロード フォルダー内の古いインストーラーとアーカイブ ({} 個、90 日以上前)", pt: "Instaladores e arquivos antigos em Downloads ({} itens, com mais de 90 dias)", zh: "下载文件夹中的旧安装程序和压缩包（{} 项，超过 90 天）", es: "Instaladores y archivos comprimidos viejos en Descargas ({} elementos, de más de 90 días)", de: "Alte Installationsprogramme und Archive in Downloads ({} Elemente, älter als 90 Tage)", fr: "Anciens installeurs et archives dans Téléchargements ({} éléments datant de plus de 90 jours)", tr: "İndirilenler'deki eski kurucular ve arşivler ({} öğe, 90 günden eski)", tw: "「下載」資料夾中的舊安裝程式與壓縮檔（{} 個項目，超過 90 天）", uk: "Старі інсталятори й архіви в теці «Завантаження» ({} шт., старші за 90 днів)", pl: "Stare instalatory i archiwa w Pobranych (elementów: {}, starsze niż 90 dni)", paths.len()),
        note: t!("Скорее всего, программы уже установлены.", "Most likely the programs are already installed.", ar: "على الأرجح البرامج مثبّتة بالفعل.", ja: "おそらくそのプログラムはすでにインストール済みです。", pt: "Provavelmente os programas já estão instalados.", zh: "程序很可能已经安装。", es: "Lo más probable es que esos programas ya estén instalados.", de: "Die Programme sind höchstwahrscheinlich bereits installiert.", fr: "Les programmes sont probablement déjà installés.", tr: "Programlar büyük olasılıkla zaten yüklü.", tw: "這些程式多半已經安裝完成。", uk: "Найімовірніше, програми вже встановлено.", pl: "Najprawdopodobniej te programy są już zainstalowane."), paths, bytes: 0, min_age: Duration::ZERO })
}

/// Biggest forgotten videos/archives/installers in the user's own folders (not cloud folders, not AppData).
fn big_old(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char, skip: &[PathBuf]) -> Vec<Item> {
    const EXT: [&str; 10] = ["mp4", "mkv", "avi", "mov", "iso", "zip", "rar", "7z", "exe", "msi"];
    let Some(me) = env::var("USERPROFILE").ok().filter(|h| on_drive(Path::new(h), drive)).map(|h| h.to_lowercase() + "\\") else { return vec![] };
    const NO: [&str; 6] = ["\\appdata\\", "\\programdata\\", "onedrive", "google drive", "dropbox", "yandex"];
    let mut c: Vec<(u64, u32)> = recs.iter()
        .filter(|(id, r)| !r.dir && tot.get(*id).is_some_and(|&s| s >= 1 << 30) && r.name.rsplit_once('.').is_some_and(|(_, e)| EXT.contains(&e.to_lowercase().as_str())))
        .map(|(&id, _)| (tot[&id], id)).collect();
    c.sort_by_key(|&(s, _)| Reverse(s));
    let note = if records_access(winrust_common::reg::get_dword(r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem", "NtfsDisableLastAccessUpdate")) {
        t!("Большой файл, который давно не открывали.", "A large file that has not been opened for a long time.", ar: "ملف كبير لم يُفتح منذ مدة طويلة.", ja: "長期間開かれていない大きなファイルです。", pt: "Um arquivo grande que não é aberto há muito tempo.", zh: "很久没有打开过的大文件。", es: "Un archivo grande que no se abre desde hace mucho.", de: "Eine große Datei, die lange nicht geöffnet wurde.", fr: "Fichier volumineux qui n’a pas été ouvert depuis longtemps.", tr: "Uzun süredir açılmamış büyük bir dosya.", tw: "很久沒有開啟過的大型檔案。", uk: "Великий файл, який давно не відкривали.", pl: "Duży plik, którego od dawna nie otwierano.")
    } else {
        t!("Большой файл, который давно не менялся. Открывали ли его, неизвестно: Windows не записывает время доступа.", "A large file that has not changed for a long time. Whether it was opened is unknown: Windows does not record access times here.", ar: "ملف كبير لم يتغيّر منذ مدة طويلة. ولا يُعرف إن كان قد فُتح: فـWindows لا يسجّل أوقات الوصول هنا.", ja: "長期間変更されていない大きなファイルです。Windows がアクセス日時を記録していないため、開かれたかどうかは不明です。", pt: "Um arquivo grande que não muda há muito tempo. Não dá para saber se foi aberto: o Windows não registra a hora de acesso aqui.", zh: "很久没有更改过的大文件。是否打开过未知：Windows 未记录访问时间。", es: "Un archivo grande que no cambia desde hace mucho. No se sabe si se abrió: Windows no registra aquí la hora de acceso.", de: "Eine große Datei, die lange nicht geändert wurde. Ob sie geöffnet wurde, ist unbekannt: Windows zeichnet hier keine Zugriffszeiten auf.", fr: "Fichier volumineux qui n’a pas changé depuis longtemps. Impossible de savoir s’il a été ouvert : Windows n’enregistre pas les dates d’accès ici.", tr: "Uzun süredir değişmemiş büyük bir dosya. Açılıp açılmadığı bilinmiyor: Windows burada erişim zamanını kaydetmiyor.", tw: "很久沒有變更過的大型檔案。是否開啟過不得而知：Windows 未記錄存取時間。", uk: "Великий файл, який давно не змінювався. Чи відкривали його, невідомо: Windows не записує час доступу.", pl: "Duży plik, który od dawna się nie zmienił. Nie wiadomo, czy był otwierany: Windows nie zapisuje tu czasu dostępu.")
    };
    let mut out = vec![];
    for (s, id) in c {
        let p = PathBuf::from(path_of(recs, id, drive).0);
        let low = p.to_string_lossy().to_lowercase();
        if !in_profile(&low, &me) || NO.iter().any(|k| low.contains(k)) || skip.contains(&p) || !p.metadata().is_ok_and(|m| quiet_for(&m, 180)) { continue; }
        out.push(Item { risk: Risk::Ask, how: How::Quarantine, label: p.to_string_lossy().into(), note, paths: vec![p], bytes: s, min_age: Duration::ZERO });
        if out.len() == 15 { break; }
    }
    out
}

fn vt() -> bool {
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut m = 0;
        GetConsoleMode(h, &mut m) != 0 && SetConsoleMode(h, m | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

/// Enter = defaults, "a" = everything, "n" = nothing, numbers (1-based, any separator) = defaults plus those.
fn select(s: &str, sel: &mut [bool]) {
    match s.trim().to_lowercase().as_str() {
        "" => {}
        "a" => sel.fill(true),
        t if t.chars().all(|c| c.is_ascii_digit() || " ,;".contains(c)) => for n in t.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<usize>().ok()) {
            if let Some(x) = sel.get_mut(n.wrapping_sub(1)) { *x = true; }
        },
        _ => sel.fill(false), // "n", "no", a typo: nothing is deleted unless the answer is understood
    }
}


mod own_bin;
mod paths;
mod quarantine;
mod system;
use own_bin::own_bin;
use paths::{idle, in_profile, linked, on_drive, quiet_for, size_of, subdirs};
use system::{free_space, measure, records_access, system_items, system_tool};

pub use quarantine::{purge, quarantined, restore};
#[cfg(test)]
pub(crate) use quarantine::non_empty_list;
use quarantine::{quarantine, remove};
#[cfg(test)]
use quarantine::{parse, save};

fn filter_items(items: &mut Vec<Item>, drive: char) {
    items.retain_mut(|i| {
        i.paths.retain(|p| on_drive(p, drive) && p.exists() && !linked(p));
        if i.paths.is_empty() { return false; }
        if i.bytes == 0 { i.bytes = i.paths.iter().map(|p| measure(i.how, p)).sum(); }
        i.how == How::Components || i.bytes >= 1 << 20 // crumbs (an "empty" recycle bin is 987 bytes) are noise
    });
}

pub fn clean(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, drive: char, apply: bool, ask: bool, all: bool, safe_only: bool) {
    let mut items = rules();
    // Portable programs ship node_modules next to package.json too and cannot be told from a project: never picked by default.
    let (node, target): (Vec<_>, Vec<_>) = projects(recs, tot, drive).into_iter().partition(|(p, _)| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("node_modules")));
    for (risk, list, label, note) in [
        (Risk::Rebuild, target, t!("Папки сборки Rust (target)", "Rust build folders (target)", ar: "مجلدات بناء Rust (target)", tw: "Rust 建置資料夾 (target)", uk: "Теки збірки Rust (target)", es: "Carpetas de compilación de Rust (target)", pl: "Foldery kompilacji Rust (target)"), t!("Пересоберутся при следующей сборке.", "They are rebuilt on the next build.", ar: "يُعاد بناؤها عند البناء التالي.", tw: "下次建置時會自動重新產生。", uk: "Перезберуться під час наступної збірки.", es: "Se reconstruyen en la siguiente compilación.", pl: "Zostaną odbudowane przy następnej kompilacji.")),
        (Risk::Ask, node, t!("Папки node_modules", "node_modules folders", ar: "مجلدات node_modules", tw: "node_modules 資料夾", uk: "Теки node_modules", es: "Carpetas node_modules", pl: "Foldery node_modules"), t!("Проекты восстановят их через npm install, а переносные программы с такими папками перестанут работать.", "Projects get them back with npm install, portable programs that carry such folders stop working.", ar: "تستعيدها المشاريع بـnpm install، وتتوقف البرامج المحمولة التي تحمل مثل هذه المجلدات عن العمل.", tw: "專案可透過 npm install 還原，但內含此資料夾的可攜式程式將會無法運作。", uk: "Проєкти відновлять їх через npm install, а портативні програми з такими теками перестануть працювати.", es: "Los proyectos las recuperan con npm install; los programas portátiles que llevan esas carpetas dejan de funcionar.", pl: "Projekty odzyskają je przez npm install, a programy przenośne zawierające takie foldery przestaną działać.")),
    ] {
        items.push(Item { risk, how: How::Remove, label: label.into(), note, min_age: Duration::ZERO, bytes: list.iter().map(|x| x.1).sum(), paths: list.into_iter().map(|x| x.0).collect() });
    }
    items.push(Item { risk: Risk::Ask, how: How::Wipe, label: t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", pl: "Kosz").into(), note: t!("Файлы, которые вы уже удалили.", "Files you have already deleted.", ar: "الملفات التي حذفتها بالفعل.", ja: "すでに削除したファイルです。", pt: "Arquivos que você já excluiu.", zh: "你已经删除的文件。", es: "Archivos que ya eliminaste.", de: "Dateien, die Sie bereits gelöscht haben.", fr: "Fichiers que vous avez déjà supprimés.", tr: "Zaten silmiş olduğun dosyalar.", tw: "您已經刪除的檔案。", uk: "Файли, які ви вже видалили.", pl: "Pliki, które już zostały przez Ciebie usunięte."), paths: own_bin(drive).into_iter().collect(), bytes: 0, min_age: Duration::ZERO });
    let dl = old_downloads(drive);
    let skip = dl.as_ref().map(|d| d.paths.clone()).unwrap_or_default();
    items.extend(dl);
    items.extend(big_old(recs, tot, drive, &skip));
    items.extend(system_items(drive));
    filter_items(&mut items, drive);
    items.sort_by_key(|i| (i.risk as u8, Reverse(i.bytes)));

    let c = vt();
    let (rst, col) = (if c { "\x1b[0m" } else { "" }, |r: Risk| if !c { "" } else { match r { Risk::Safe => "\x1b[32m", Risk::Rebuild => "\x1b[33m", Risk::Ask => "\x1b[31m" } });
    let mut last = None;
    for (n, i) in items.iter().enumerate() {
        if last != Some(i.risk) {
            last = Some(i.risk);
            println!("\n{}{}{rst}", col(i.risk), match i.risk {
                Risk::Safe => t!("БЕЗОПАСНО: Windows и программы создадут это заново сами", "SAFE: Windows and programs recreate this on their own", ar: "آمن: يعيد Windows والبرامج إنشاء هذا بنفسها", ja: "安全: Windows とプログラムが自動的に再作成します", pt: "SEGURO: o Windows e os programas recriam isso sozinhos", zh: "安全：Windows 和程序会自行重新创建", es: "SEGURO: Windows y los programas lo vuelven a crear solos", de: "SICHER: Windows und Programme erstellen dies selbst neu", fr: "SANS RISQUE : Windows et les programmes les recréent automatiquement", tr: "GÜVENLİ: Windows ve programlar kendileri yeniden oluşturur", tw: "安全：Windows 與程式會自行重新建立", uk: "БЕЗПЕЧНО: Windows і програми створять це заново самі", pl: "BEZPIECZNE: Windows i programy same to odtworzą"),
                Risk::Rebuild => t!("МОЖНО УДАЛИТЬ: пересоздастся, но первое время может работать чуть медленнее", "CAN BE DELETED: it is recreated, but may run a little slower for a while", ar: "يمكن حذفه: يُعاد إنشاؤه، لكنه قد يعمل أبطأ قليلًا لبعض الوقت", ja: "削除可能: 再作成されますが、しばらく動作が少し遅くなることがあります", pt: "PODE EXCLUIR: é recriado, mas pode ficar um pouco mais lento por um tempo", zh: "可以删除：会自动重建，但可能暂时运行稍慢", es: "SE PUEDE ELIMINAR: se vuelve a crear, pero puede ir un poco más lento durante un tiempo", de: "KANN GELÖSCHT WERDEN: wird neu erstellt, kann aber eine Weile etwas langsamer laufen", fr: "SUPPRIMABLE : l’élément est recréé, mais le système peut être un peu plus lent pendant un moment", tr: "SİLİNEBİLİR: yeniden oluşturulur ama bir süre yavaş çalışabilir", tw: "可刪除：會自動重建，但短時間內執行可能稍微變慢", uk: "МОЖНА ВИДАЛИТИ: створиться знову, але спершу може працювати трохи повільніше", pl: "MOŻNA USUNĄĆ: zostanie odtworzone, ale przez chwilę może działać nieco wolniej"),
                Risk::Ask => t!("ТОЛЬКО ПО ВАШЕМУ ВЫБОРУ: проверьте, что это вам не нужно", "YOUR CHOICE ONLY: make sure you do not need this", ar: "اختيارك فقط: تأكد أنك لا تحتاج هذا", ja: "ご自身で判断: 不要かどうか確認してください", pt: "SÓ VOCÊ DECIDE: confirme que você não precisa disso", zh: "仅由你决定：请确认你不需要此项", es: "SOLO SI TÚ LO DECIDES: asegúrate de que no lo necesitas", de: "NUR NACH IHRER WAHL: Stellen Sie sicher, dass Sie das nicht brauchen", fr: "À VOUS DE DÉCIDER : vérifiez que vous n’en avez pas besoin", tr: "YALNIZCA SENİN KARARIN: buna gerçekten ihtiyacın olmadığından emin ol", tw: "自行決定：請確認您不再需要此項目", uk: "ЛИШЕ НА ВАШ РОЗСУД: переконайтеся, що це вам не потрібно", pl: "TYLKO TWOJA DECYZJA: upewnij się, że tego nie potrzebujesz"),
            });
        }
        let fate = match (i.risk, i.how) { (Risk::Ask, How::Quarantine) => t!(" Уйдёт в карантин на 30 дней, можно вернуть (rs-du --restore).", " It goes to quarantine for 30 days and can be restored (rs-du --restore).", ar: " يذهب إلى الحجر لمدة 30 يومًا ويمكن استعادته (rs-du --restore).", ja: "30 日間は隔離され、復元できます (rs-du --restore)。", pt: " Vai para a quarentena por 30 dias e pode ser restaurado (rs-du --restore).", zh: " 会进入隔离区保留 30 天，可以恢复（rs-du --restore）。", es: " Va a cuarentena durante 30 días y se puede restaurar (rs-du --restore).", de: " Es kommt für 30 Tage in die Quarantäne und kann wiederhergestellt werden (rs-du --restore).", fr: " Il est mis en quarantaine pendant 30 jours et peut être restauré (rs-du --restore).", tr: " 30 gün karantinada tutulur ve geri yüklenebilir (rs-du --restore).", tw: " 將移至隔離區保留 30 天，可透過 rs-du --restore 還原。", uk: " Переміститься до карантину на 30 днів, можна відновити (rs-du --restore).", pl: " Trafi do kwarantanny na 30 dni i można to przywrócić (rs-du --restore)."), (Risk::Ask, How::Wipe | How::Remove) => t!(" Удалится навсегда.", " It is deleted permanently.", ar: " يُحذف نهائيًا.", ja: "完全に削除されます。", pt: " É excluído permanentemente.", zh: " 将永久删除。", es: " Se elimina de forma permanente.", de: " Es wird dauerhaft gelöscht.", fr: " Il est SUPPRIMÉ DÉFINITIVEMENT.", tr: " Kalıcı olarak silinir.", tw: " 將永久刪除。", uk: " Буде видалено назавжди.", pl: " Zostanie trwale usunięte."), _ => "" };
        println!("{:>3}. {:>9}  {}\n{:>16}{}{fate}", n + 1, if i.how == How::Components { "?".into() } else { human(i.bytes) }, i.label, "", i.note);
    }
    let mut sel: Vec<bool> = items.iter().map(|i| all || if safe_only { i.risk == Risk::Safe } else { i.risk != Risk::Ask }).collect();
    let sum = |sel: &[bool]| -> u64 { items.iter().zip(sel).filter(|(_, s)| **s).map(|(i, _)| i.bytes).sum() };
    println!("{}", tf!("\nМожно освободить: {} безопасно, {} всего ({} мест)", "\nYou can free: {} safely, {} in total ({} places)", ar: "\nيمكنك تحرير: {} بأمان، و{} إجمالًا ({} مواضع)", ja: "\n解放できる容量: 安全なもの {}、合計 {} ({} 件)", pt: "\nVocê pode liberar: {} com segurança, {} no total ({} locais)", zh: "\n可以安全释放：{}，总计 {}（{} 处）", es: "\nPuedes liberar: {} de forma segura, {} en total ({} lugares)", de: "\nSie können {} sicher freigeben, insgesamt {} ({} Orte)", fr: "\nEspace récupérable : {} sans risque, {} au total ({} emplacements)", tr: "\nGüvenle açılabilecek alan: {}. Toplam: {} ({} konum)", tw: "\n可安全釋放：{}，總計 {}（{} 處）", uk: "\nМожна звільнити: {} безпечно, {} усього ({} місць)", pl: "\nMożesz zwolnić: {} bezpiecznie, {} łącznie (miejsc: {})", human(sum(&sel)), human(items.iter().map(|i| i.bytes).sum()), items.len()));
    let line = |p: &str| { print!("{p}"); let _ = std::io::stdout().flush(); let mut l = String::new(); if std::io::stdin().read_line(&mut l).unwrap_or(0) == 0 { l.push('n'); } l };
    if !apply && !ask { println!("{}", t!("(только просмотр; --apply удалит безопасное, --apply --all всё, --apply --safe только зелёное)", "(preview only; --apply deletes the safe items, --apply --all everything, --apply --safe only the green ones)", ar: "(معاينة فقط؛ --apply يحذف العناصر الآمنة، و--apply --all كل شيء، و--apply --safe الخضراء فقط)", ja: "(プレビューのみ。--apply で安全な項目を削除、--apply --all ですべて、--apply --safe で緑の項目のみ)", pt: "(apenas visualização; --apply exclui os itens seguros, --apply --all tudo, --apply --safe só os verdes)", zh: "（仅预览；--apply 删除安全项，--apply --all 删除全部，--apply --safe 只删除绿色项）", es: "(solo vista previa; --apply elimina lo seguro, --apply --all todo, --apply --safe solo lo verde)", de: "(nur Vorschau; --apply löscht die sicheren Elemente, --apply --all alles, --apply --safe nur die grünen)", fr: "(aperçu uniquement ; --apply supprime les éléments sans risque, --apply --all supprime tout, --apply --safe supprime uniquement les éléments verts)", tr: "(yalnızca önizleme; --apply güvenli öğeleri, --apply --all hepsini, --apply --safe yalnızca yeşilleri siler)", tw: "（僅供預覽；--apply 刪除安全項目，--apply --all 刪除全部，--apply --safe 僅刪除綠色項目）", uk: "(лише перегляд; --apply видалить безпечні, --apply --all — усе, --apply --safe — лише зелені)", pl: "(tylko podgląd; --apply usuwa elementy bezpieczne, --apply --all wszystko, --apply --safe tylko zielone)")); return; }
    if !apply {
        select(&line(t!("Enter = очистить безопасное (зелёное и жёлтое), a = всё, 12,13 = безопасное + эти номера, n = отмена: ", "Enter = clean the safe items (green and yellow), a = everything, 12,13 = safe + these numbers, n = cancel:", ar: "Enter = تنظيف العناصر الآمنة (الخضراء والصفراء)، a = كل شيء، 12,13 = الآمنة + هذه الأرقام، n = إلغاء:", ja: "Enter = 安全な項目 (緑と黄) を削除、a = すべて、12,13 = 安全な項目 + 指定番号、n = キャンセル:", pt: "Enter = limpar os itens seguros (verdes e amarelos), a = tudo, 12,13 = seguros + esses números, n = cancelar:", zh: "Enter = 清理安全项（绿色和黄色），a = 全部，12,13 = 安全项 + 这些编号，n = 取消：", es: "Enter = limpiar lo seguro (verde y amarillo), a = todo, 12,13 = lo seguro + esos números, n = cancelar:", de: "Enter = sichere Elemente bereinigen (grün und gelb), a = alles, 12,13 = sichere + diese Nummern, n = abbrechen: ", fr: "Entrée = nettoyer les éléments sans risque (verts et jaunes), a = tout, 12,13 = sans risque + ces numéros, n = annuler :", tr: "Enter = güvenli öğeleri temizle (yeşil ve sarı), a = hepsi, 12,13 = güvenliler + bu numaralar, n = iptal:", tw: "Enter = 清理安全項目（綠色與黃色）、a = 全部、12,13 = 安全項目 + 指定編號、n = 取消：", uk: "Enter = очистити безпечне (зелене й жовте), a = усе, 12,13 = безпечне + ці номери, n = скасувати: ", pl: "Enter = wyczyść elementy bezpieczne (zielone i żółte), a = wszystko, 12,13 = bezpieczne + te numery, n = anuluj:")), &mut sel);
    }
    if !sel.contains(&true) { if ask { line(t!("Ничего не удалено. Нажмите Enter, чтобы закрыть.", "Nothing was deleted. Press Enter to close.", ja: "何も削除されませんでした。Enter キーを押すと閉じます。", pt: "Nada foi excluído. Pressione Enter para fechar.", zh: "未删除任何内容。按 Enter 关闭。", es: "No se eliminó nada. Pulsa Enter para cerrar.", de: "Es wurde nichts gelöscht. Drücken Sie Enter zum Schließen.", fr: "Aucun élément n’a été supprimé. Appuyez sur Entrée pour fermer.", tr: "Hiçbir şey silinmedi. Kapatmak için Enter'a basın.", tw: "未刪除任何項目。按 Enter 鍵關閉。", uk: "Нічого не видалено. Натисніть Enter, щоб закрити.", ar: "لم يُحذف شيء. اضغط Enter للإغلاق.", pl: "Nic nie usunięto. Naciśnij Enter, aby zamknąć.")); } return; }

    purge(drive, false);
    let log = env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("rs-du")).unwrap_or_default();
    let _ = fs::create_dir_all(&log);
    if !linked(&log) && let Ok(mut f) = fs::File::create(log.join("clean-log.txt")) {
        for (i, _) in items.iter().zip(&sel).filter(|(_, s)| **s) { for p in &i.paths { let _ = writeln!(f, "{}\t{}", i.bytes, p.display()); } }
    }
    let (stamp, mut seq, mut freed, mut held) = (now(), 0, 0u64, 0u64);
    for (i, _) in items.iter().zip(&sel).filter(|(_, s)| **s) {
        if matches!(i.how, How::Components | How::Hibernation) {
            let before = free_space(drive);
            let ok = if i.how == How::Components {
                system_tool("dism.exe", &["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
            } else {
                // a size somebody set by hand keeps the file full until it is reset
                system_tool("powercfg.exe", &["/h", "/type", "reduced"]) || (system_tool("powercfg.exe", &["/h", "/size", "0"]) && system_tool("powercfg.exe", &["/h", "/type", "reduced"]))
            };
            if ok { freed += free_space(drive).saturating_sub(before); } else { println!("{}", tf!("не удалось убрать: {}", "could not remove: {}", ar: "تعذّرت إزالة: {}", ja: "削除できませんでした: {}", pt: "não foi possível remover: {}", zh: "无法移除：{}", es: "no se pudo eliminar: {}", de: "konnte nicht entfernt werden: {}", fr: "impossible de supprimer : {}", tr: "kaldırılamadı: {}", tw: "無法移除：{}", uk: "не вдалося прибрати: {}", pl: "nie udało się usunąć: {}", i.label)); }
            continue;
        }
        for p in &i.paths {
            if linked(p) { continue; } // again: the answer above may have taken minutes
            match i.how {
                How::Components | How::Hibernation => {}
                How::Wipe => wipe(p, i.min_age),
                How::Remove => remove(p),
                How::Quarantine => { seq += 1; if !quarantine(p, stamp, seq) { println!("{}", tf!("не удалось убрать: {}", "could not remove: {}", ar: "تعذّرت إزالة: {}", ja: "削除できませんでした: {}", pt: "não foi possível remover: {}", zh: "无法移除：{}", es: "no se pudo eliminar: {}", de: "konnte nicht entfernt werden: {}", fr: "impossible de supprimer : {}", tr: "kaldırılamadı: {}", tw: "無法移除：{}", uk: "не вдалося прибрати: {}", pl: "nie udało się usunąć: {}", p.display())); } }
            }
        }
        let left: u64 = i.paths.iter().map(|p| measure(i.how, p)).sum();
        let gone = i.bytes.saturating_sub(left);
        if i.how == How::Quarantine { held += gone } else { freed += gone }
        if left > 0 && i.how != How::Quarantine { println!("{}", tf!("частично осталось {} (занято программой или нет прав): {}", "partially left {} (in use by a program or no rights): {}", ar: "بقي جزئيًا {} (قيد الاستخدام من برنامج أو بلا صلاحيات): {}", ja: "{} が残りました (プログラムが使用中、または権限がありません): {}", pt: "{} restaram parcialmente (em uso por um programa ou sem permissão): {}", zh: "部分残留 {}（被程序占用或没有权限）：{}", es: "quedó en parte {} (en uso por un programa o sin permisos): {}", de: "teilweise übrig geblieben: {} (von einem Programm verwendet oder keine Rechte): {}", fr: "{} partiellement conservé (utilisé par un programme ou droits insuffisants) : {}", tr: "{} kısmen kaldı (program kullanıyor veya izin yok): {}", tw: "部分殘留 {}（正被程式使用中或權限不足）：{}", uk: "частково залишилося {} (зайнято програмою або немає прав): {}", pl: "częściowo pozostawiono {} (używane przez program lub brak uprawnień): {}", human(left), i.label)); }
    }
    println!("{}", tf!("\nОсвобождено: {}. В карантине: {} (место вернётся через {QUAR_DAYS} дней или после rs-du --purge).", "\nFreed: {}. In quarantine: {} (the space returns in {QUAR_DAYS} days or after rs-du --purge).", ja: "\n解放: {}。隔離中: {} ({QUAR_DAYS} 日後、または rs-du --purge の後に容量が戻ります)。", pt: "\nLiberado: {}. Em quarentena: {} (o espaço volta em {QUAR_DAYS} dias ou após rs-du --purge).", zh: "已释放：{}。隔离区中：{}（这部分空间将在 {QUAR_DAYS} 天后或执行 rs-du --purge 后收回）。", es: "\nLiberado: {}. En cuarentena: {} (el espacio vuelve en {QUAR_DAYS} días o tras rs-du --purge).", de: "\nFreigegeben: {}. In Quarantäne: {} (der Platz wird in {QUAR_DAYS} Tagen oder nach rs-du --purge frei).", fr: "\nEspace libéré : {}. En quarantaine : {} (l’espace sera récupéré dans {QUAR_DAYS} jours ou après rs-du --purge).", tr: "\nAçılan alan: {}. Karantinada: {} (alan {QUAR_DAYS} gün sonra veya rs-du --purge ile geri alınır).", tw: "\n已釋放：{}。隔離區中：{}（空間將於 {QUAR_DAYS} 天後或執行 rs-du --purge 後釋出）。", uk: "\nЗвільнено: {}. У карантині: {} (місце повернеться через {QUAR_DAYS} днів або після rs-du --purge).", ar: "\nحُرّرت: {}. في الحجر: {} (تعود المساحة بعد {QUAR_DAYS} يومًا أو بعد rs-du --purge).", pl: "\nZwolniono: {}. W kwarantannie: {} (miejsce wróci za {QUAR_DAYS} dni lub po rs-du --purge).", human(freed), human(held)));
    println!("{}", tf!("Список: {}", "List: {}", ja: "一覧: {}", pt: "Lista: {}", zh: "列表：{}", es: "Lista: {}", de: "Liste: {}", fr: "Liste : {}", tr: "Liste: {}", tw: "清單：{}", uk: "Список: {}", ar: "القائمة: {}", pl: "Lista: {}", log.join("clean-log.txt").display()));
    if ask { line(t!("Нажмите Enter, чтобы закрыть.", "Press Enter to close.", ja: "Enter キーを押すと閉じます。", pt: "Pressione Enter para fechar.", zh: "按 Enter 关闭。", es: "Pulsa Enter para cerrar.", de: "Drücken Sie Enter zum Schließen.", fr: "Appuyez sur Entrée pour fermer.", tr: "Kapatmak için Enter'a basın.", tw: "按 Enter 鍵關閉。", uk: "Натисніть Enter, щоб закрити.", ar: "اضغط Enter للإغلاق.", pl: "Naciśnij Enter, aby zamknąć.")); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_defaults_all_none_and_numbers() {
        let mut s = [true, true, false, false];
        select("", &mut s); assert_eq!(s, [true, true, false, false]);
        select("4", &mut s); assert_eq!(s, [true, true, false, true]);
        select("3, 99,0", &mut s); assert_eq!(s, [true, true, true, true]);
        select("n", &mut s); assert_eq!(s, [false; 4]);
        for no in ["no", "q", "нет", "exit", "1 no"] { let mut s = [true; 4]; select(no, &mut s); assert_eq!(s, [false; 4], "{no}"); }
        select("a", &mut s); assert_eq!(s, [true; 4]);
    }

    #[test]
    fn filter_items_scopes_clean_items_to_target_drive() {
        let d = env::temp_dir().join(format!("rs-du-test-drive-filter-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let cache = d.join("cache");
        let winsxs = d.join("WinSxS");
        fs::create_dir_all(&cache).unwrap();
        fs::create_dir_all(&winsxs).unwrap();
        fs::write(cache.join("big.bin"), vec![0u8; 1 << 20]).unwrap();
        let drive = d.to_string_lossy().chars().next().unwrap().to_ascii_uppercase();
        let other = if drive == 'Z' { 'Y' } else { 'Z' };
        let make = || vec![
            Item { risk: Risk::Safe, how: How::Wipe, label: "temp".into(), note: "", paths: vec![cache.clone(), PathBuf::from(format!("{other}:\\Temp"))], bytes: 0, min_age: Duration::ZERO },
            Item { risk: Risk::Ask, how: How::Components, label: "winsxs".into(), note: "", paths: vec![winsxs.clone()], bytes: 0, min_age: Duration::ZERO },
            Item { risk: Risk::Rebuild, how: How::Remove, label: "target".into(), note: "", paths: vec![cache.clone()], bytes: 2 << 20, min_age: Duration::ZERO },
        ];
        let mut on_other = make();
        filter_items(&mut on_other, other);
        assert!(on_other.is_empty(), "items from {drive}: must not survive when cleaning {other}:");
        let mut on_same = make();
        filter_items(&mut on_same, drive);
        assert_eq!(on_same.len(), 3);
        assert_eq!(on_same[0].paths, vec![cache.clone()]);
        assert_eq!(on_same[0].bytes, 1 << 20);
        assert!(on_same[1].how == How::Components);
        assert_eq!(on_same[1].paths, vec![winsxs.clone()]);
        if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
            let home_drive = home.to_string_lossy().chars().next().unwrap().to_ascii_uppercase();
            let diff = if home_drive == 'Z' { 'Y' } else { 'Z' };
            assert!(old_downloads(diff).is_none());
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn last_access_setting() {
        for (value, on) in [(None, true), (Some(0), true), (Some(2), true), (Some(0x8000_0002), true), (Some(1), false), (Some(3), false), (Some(0x8000_0001), false), (Some(0x8000_0003), false)] {
            assert_eq!(records_access(value), on, "{value:x?}");
        }
    }

    #[test]
    fn windows_items_are_offered_only_on_its_own_drive_and_never_by_default() {
        let win = env::var("SystemRoot").unwrap().chars().next().unwrap();
        assert!(system_items(win).iter().all(|i| i.risk == Risk::Ask) && !system_items(win).is_empty());
        assert!(system_items(if win.eq_ignore_ascii_case(&'Z') { 'Y' } else { 'Z' }).is_empty());
    }

    #[test]
    fn rule_paths_are_absolute() {
        // a missing env var must never turn into a relative path that wipes something in the current dir
        for i in rules() { for p in &i.paths { assert!(p.is_absolute(), "{}", p.display()); } }
    }

    #[test]
    fn manifest_round_trip() {
        let d = env::temp_dir().join("rs-du-test-manifest");
        let _ = fs::create_dir_all(&d);
        let m = d.join("manifest.tsv");
        save(&m, &[(5, r"C:\a".into(), r"C:\.rs-du-quarantine\5\1_a".into())]);
        assert_eq!(parse(&fs::read_to_string(&m).unwrap(), 'c'), vec![(5, PathBuf::from(r"C:\a"), PathBuf::from(r"C:\.rs-du-quarantine\5\1_a"))]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn manifest_rows_outside_the_quarantine_are_dropped() {
        let t = [r"C:\Windows\System32", r"C:\.rs-du-quarantine\..\Windows", r"D:\.rs-du-quarantine\1\a"].map(|q| format!("0\tC:\\x\t{q}")).join("\n");
        assert!(parse(&t, 'C').is_empty());
    }
}
