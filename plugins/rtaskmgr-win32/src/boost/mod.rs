//! Страница «Ускорение»: профили «Игра»/«Работа», кэш памяти, лишние процессы оболочки и группы debloat
//! (апдейтеры, исключения Defender, NTFS, блокировка рекламы в hosts, фоновая работа, VBS). Всё обратимо; долгие действия идут в фоновом потоке,
//! результат забирает такт окна (`take_done`).
use std::{
    fs,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    sync::Mutex,
};

mod profiles;
mod shell;

#[cfg(test)]
pub use profiles::parse_profile;
use profiles::{active_profile, donor_pids, profile_off, profile_on};
use shell::{shell_any_blocked, shell_blocked, shell_set};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Game,
    Work,
    MemNow,
    MemAuto,
    Calm,
    Shell,
    Updaters,
    Defender,
    Ntfs,
    Dns,
    Background,
    Vbs,
}

pub const ALL: [Id; 12] = [Id::Game, Id::Work, Id::MemNow, Id::MemAuto, Id::Calm, Id::Shell, Id::Updaters, Id::Defender, Id::Ntfs, Id::Dns, Id::Background, Id::Vbs];

impl Id {
    pub fn key(self) -> &'static str {
        match self {
            Id::Game => "game",
            Id::Work => "work",
            Id::MemNow => "memnow",
            Id::MemAuto => "memauto",
            Id::Calm => "calm",
            Id::Shell => "shell",
            Id::Updaters => "updaters",
            Id::Defender => "defender",
            Id::Ntfs => "ntfs",
            Id::Dns => "dns",
            Id::Background => "background",
            Id::Vbs => "vbs",
        }
    }
    pub fn from_key(k: &str) -> Option<Id> {
        ALL.iter().copied().find(|i| i.key() == k)
    }
    pub fn title(self) -> &'static str {
        match self {
            Id::Game => t!("Профиль «Игра»", "'Game' profile", ar: "ملف 'الألعاب'", ja: "「ゲーム」プロファイル", pt: "Perfil 'Jogo'", zh: "「游戏」配置", es: "Perfil «Juego»", de: "Profil „Spiel“", fr: "Profil « Jeu »", tr: "'Oyun' profili", tw: "「遊戲」設定檔", uk: "Профіль «Гра»", it: "Profilo 'Gioco'"),
            Id::Work => t!("Профиль «Работа»", "'Work' profile", ar: "ملف 'العمل'", ja: "「作業」プロファイル", pt: "Perfil 'Trabalho'", zh: "「工作」配置", es: "Perfil «Trabajo»", de: "Profil „Arbeit“", fr: "Profil « Travail »", tr: "'İş' profili", tw: "「工作」設定檔", uk: "Профіль «Робота»", it: "Profilo 'Lavoro'"),
            Id::MemNow => t!("Очистить кэш памяти сейчас", "Clear memory cache now", ar: "مسح مخزن الذاكرة المؤقت الآن", ja: "メモリ キャッシュを今すぐクリア", pt: "Limpar o cache de memória agora", zh: "立即清理内存缓存", es: "Vaciar la caché de memoria ahora", de: "Arbeitsspeicher-Cache jetzt leeren", fr: "Vider le cache mémoire maintenant", tr: "Bellek önbelleğini şimdi temizle", tw: "立即清除記憶體快取", uk: "Очистити кеш пам'яті зараз", it: "Svuota ora la cache della memoria"),
            Id::MemAuto => t!("Очищать кэш памяти при нехватке", "Clear memory cache when it runs short", ar: "مسح مخزن الذاكرة المؤقت عند نقصها", ja: "メモリ不足時にメモリ キャッシュをクリア", pt: "Limpar o cache de memória quando ele ficar escasso", zh: "内存不足时清理内存缓存", es: "Vaciar la caché de memoria cuando falte", de: "Arbeitsspeicher-Cache leeren, wenn der Speicher knapp wird", fr: "Vider le cache mémoire lorsque la mémoire disponible devient insuffisante", tr: "Bellek azalınca önbelleği temizle", tw: "記憶體不足時自動清除快取", uk: "Очищувати кеш пам'яті за нестачі", it: "Svuota la cache della memoria quando scarseggia"),
            Id::Calm => t!("Умный фон", "Quiet background programs", ar: "برامج خلفية هادئة", ja: "バックグラウンドのプログラムを抑える", pt: "Programas em segundo plano discretos", zh: "安静的后台程序", es: "Programas en segundo plano discretos", de: "Ruhige Hintergrundprogramme", fr: "Programmes discrets en arrière-plan", tr: "Sessiz arka plan programları", tw: "安靜的背景程式", uk: "Розумний фон", it: "Programmi in background silenziosi"),
            Id::Shell => t!("Не запускать лишние процессы оболочки", "Block unneeded shell processes", ar: "حظر عمليات الواجهة غير اللازمة", ja: "不要なシェル プロセスをブロック", pt: "Bloquear processos de shell desnecessários", zh: "阻止不需要的外壳进程", es: "Bloquear procesos del shell innecesarios", de: "Unnötige Shell-Prozesse blockieren", fr: "Bloquer les processus shell inutiles", tr: "Gereksiz kabuk işlemlerini engelle", tw: "封鎖不需要的殼層處理程序", uk: "Не запускати зайві процеси оболонки", it: "Blocca i processi della shell non necessari"),
            Id::Updaters => t!("Один обновлятор через winget", "One updater through winget", ar: "محدّث واحد عبر winget", ja: "winget による一括アップデーター", pt: "Um único atualizador via winget", zh: "通过 winget 统一更新", es: "Un solo actualizador mediante winget", de: "Ein Updater über winget", fr: "Un seul programme de mise à jour via winget", tr: "winget ile tek güncelleyici", tw: "透過 winget 統一更新", uk: "Один засіб оновлення через winget", it: "Un solo updater tramite winget"),
            Id::Defender => t!("Исключения Defender для сборок и игр", "Defender exclusions for builds and games", ar: "استثناءات Defender للبناء والألعاب", ja: "ビルドとゲーム用の Defender 除外", pt: "Exclusões do Defender para compilações e jogos", zh: "为编译和游戏添加 Defender 排除项", es: "Exclusiones de Defender para compilaciones y juegos", de: "Defender-Ausnahmen für Builds und Spiele", fr: "Exclusions Defender pour les compilations et les jeux", tr: "Derleme ve oyunlar için Defender istisnaları", tw: "為建置與遊戲新增 Defender 排除項目", uk: "Виключення Defender для збірок та ігор", it: "Esclusioni di Defender per build e giochi"),
            Id::Ntfs => t!("Быстрее NTFS", "Faster NTFS", ar: "NTFS أسرع", ja: "高速 NTFS", pt: "NTFS mais rápido", zh: "加速 NTFS", es: "NTFS más rápido", de: "Schnelleres NTFS", fr: "NTFS plus rapide", tr: "Daha hızlı NTFS", tw: "加速 NTFS", uk: "Швидша NTFS", it: "NTFS più veloce"),
            Id::Dns => t!("Блокировать рекламу (hosts)", "Block ads (hosts)", ar: "حظر الإعلانات (hosts)", ja: "広告をブロック (hosts)", pt: "Bloquear anúncios (hosts)", zh: "拦截广告（hosts）", es: "Bloquear anuncios (hosts)", de: "Werbung blockieren (hosts)", fr: "Bloquer les publicités (fichier hosts)", tr: "Reklamları engelle (hosts)", tw: "封鎖廣告（hosts）", uk: "Блокувати рекламу (hosts)", it: "Blocca la pubblicità (hosts)"),
            Id::Background => t!("Меньше фоновой работы", "Less background work", ar: "عمل أقل في الخلفية", ja: "バックグラウンド処理を減らす", pt: "Menos trabalho em segundo plano", zh: "减少后台活动", es: "Menos trabajo en segundo plano", de: "Weniger Hintergrundarbeit", fr: "Réduire les tâches en arrière-plan", tr: "Arka planda daha az işlem", tw: "減少背景作業", uk: "Менше фонової роботи", it: "Meno lavoro in background"),
            Id::Vbs => t!("Выключить VBS и целостность памяти", "Turn off VBS and memory integrity", ar: "إيقاف VBS وسلامة الذاكرة", ja: "VBS とメモリ整合性をオフ", pt: "Desligar VBS e integridade de memória", zh: "关闭 VBS 和内存完整性", es: "Desactivar VBS e integridad de memoria", de: "VBS und Speicherintegrität ausschalten", fr: "Désactiver VBS et l’intégrité de la mémoire", tr: "VBS ve bellek bütünlüğünü kapat", tw: "關閉 VBS 與記憶體完整性", uk: "Вимкнути VBS і цілісність пам'яті", it: "Disattiva VBS e integrità della memoria"),
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Id::Game => t!("Останавливает Windows Update, BITS, оптимизацию доставки, печать, телеметрию; закрывает OneDrive, Teams, Dropbox, Google Drive, Phone Link, виджеты; пока профиль включён, фоновые программы, занявшие больше половины ядра, переходят в режим эффективности (нужна панель topbar). «Выключить» всё запускает обратно.", "Stops Windows Update, BITS, Delivery Optimization, printing, telemetry; closes OneDrive, Teams, Dropbox, Google Drive, Phone Link, widgets; while it is on, background programs that use over half a core get efficiency mode (needs the topbar). 'Disable' starts everything again.", ar: "يوقف Windows Update وBITS وDelivery Optimization والطباعة والقياس عن بُعد؛ ويغلق OneDrive وTeams وDropbox وGoogle Drive وPhone Link والأدوات؛ وأثناء عمله، تحصل برامج الخلفية التي تستخدم أكثر من نصف نواة على وضع الكفاءة (يحتاج topbar). و'تعطيل' يعيد تشغيل كل شيء.", ja: "Windows Update、BITS、配信の最適化、印刷、テレメトリを停止し、OneDrive、Teams、Dropbox、Google Drive、スマートフォン連携、ウィジェットを終了します。有効な間、コアの半分以上を使うバックグラウンドのプログラムは効率モードになります (topbar が必要)。「無効にする」とすべて再開します。", pt: "Para o Windows Update, o BITS, a Otimização de Entrega, a impressão e a telemetria; fecha OneDrive, Teams, Dropbox, Google Drive, Phone Link e widgets; enquanto ativo, programas em segundo plano que usam mais de meio núcleo entram no modo de eficiência (requer a topbar). 'Desativar' inicia tudo de novo.", zh: "停止 Windows Update、BITS、传递优化、打印、遥测；关闭 OneDrive、Teams、Dropbox、Google Drive、手机连接、小组件；开启期间，占用超过半个核心的后台程序会进入效率模式（需要 topbar）。「禁用」会重新启动所有项目。", es: "Detiene Windows Update, BITS, Optimización de distribución, la impresión y la telemetría; cierra OneDrive, Teams, Dropbox, Google Drive, Vínculo móvil y los widgets; mientras está activo, los programas en segundo plano que usan más de medio núcleo pasan al modo de eficiencia (necesita topbar). «Deshabilitar» lo vuelve a iniciar todo.", de: "Beendet Windows Update, BITS, Übermittlungsoptimierung, Drucken und Telemetrie; schließt OneDrive, Teams, Dropbox, Google Drive, Phone Link und Widgets; solange das Profil aktiv ist, erhalten Hintergrundprogramme, die mehr als einen halben Kern nutzen, den Effizienzmodus (erfordert topbar). „Deaktivieren“ startet alles wieder.", fr: "Arrête Windows Update, BITS, Delivery Optimization, l’impression et la télémétrie ; ferme OneDrive, Teams, Dropbox, Google Drive, Phone Link et les widgets. Tant que cette option est activée, les programmes en arrière-plan qui utilisent plus d’un demi-cœur passent en mode efficacité (nécessite la topbar). « Désactiver » redémarre tous les services et programmes.", tr: "Windows Update, BITS, Teslim İyileştirme, yazdırma ve telemetriyi durdurur; OneDrive, Teams, Dropbox, Google Drive, Telefon Bağlantısı ve widget'ları kapatır. Açıkken yarım çekirdekten fazla kullanan arka plan programları verimlilik moduna alınır (topbar gerekir). 'Devre dışı bırak' her şeyi yeniden başlatır.", tw: "停止 Windows Update、BITS、傳遞最佳化、列印與遙測；關閉 OneDrive、Teams、Dropbox、Google Drive、手機連結與小工具；開啟期間，使用超過半個核心的背景程式會套用效率模式（需搭配 topbar）。按一下「停用」會重新啟動所有項目。", uk: "Зупиняє Windows Update, BITS, оптимізацію доставки, друк, телеметрію; закриває OneDrive, Teams, Dropbox, Google Drive, Phone Link, віджети; поки профіль увімкнено, фонові програми, що займають понад половину ядра, переходять у режим ефективності (потрібна панель topbar). «Вимкнути» запускає все назад.", it: "Arresta Windows Update, BITS, Ottimizzazione recapito, la stampa, la telemetria; chiude OneDrive, Teams, Dropbox, Google Drive, Collegamento al telefono, i widget; mentre è attivo, i programmi in background che usano più di metà di un core passano in modalità efficienza (richiede la topbar). 'Disabilita' riavvia tutto."),
            Id::Work => t!("Закрывает Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox и Game Bar, останавливает их службы. «Выключить» запускает лаунчеры обратно.", "Closes Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox and Game Bar, stops their services. 'Disable' starts the launchers again.", ar: "يغلق Steam وEpic وBattle.net وEA وUbisoft وGOG وOverwolf وXbox وGame Bar، ويوقف خدماتها. و'تعطيل' يعيد تشغيل المشغّلات.", ja: "Steam、Epic、Battle.net、EA、Ubisoft、GOG、Overwolf、Xbox、Game Bar を終了し、それらのサービスを停止します。「無効にする」とランチャーを再び起動します。", pt: "Fecha Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox e Game Bar e para os serviços deles. 'Desativar' inicia os lançadores de novo.", zh: "关闭 Steam、Epic、Battle.net、EA、Ubisoft、GOG、Overwolf、Xbox 和 Game Bar，并停止其服务。「禁用」会重新启动这些启动器。", es: "Cierra Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox y Game Bar, y detiene sus servicios. «Deshabilitar» vuelve a abrir los lanzadores.", de: "Schließt Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox und Game Bar und beendet deren Dienste. „Deaktivieren“ startet die Launcher wieder.", fr: "Ferme Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox et Game Bar, et arrête leurs services. « Désactiver » relance les lanceurs.", tr: "Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox ve Game Bar'ı kapatıp hizmetlerini durdurur. 'Devre dışı bırak' başlatıcıları geri açar.", tw: "關閉 Steam、Epic、Battle.net、EA、Ubisoft、GOG、Overwolf、Xbox 與 Game Bar，並停止其相關服務。按一下「停用」會重新啟動這些啟動器。", uk: "Закриває Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox та Game Bar, зупиняє їхні служби. «Вимкнути» запускає лаунчери знову.", it: "Chiude Steam, Epic, Battle.net, EA, Ubisoft, GOG, Overwolf, Xbox e Game Bar, e ne arresta i servizi. 'Disabilita' riavvia i launcher."),
            Id::MemNow => t!("Сбрасывает список standby (кэш файлов, который никто не держит), как ISLC. Помогает от рывков в играх, когда свободной памяти нет.", "Drops the standby list (cached file data nobody holds), like ISLC. Helps against stutter in games when no memory is free.", ar: "يُسقط قائمة الاستعداد (بيانات ملفات مخزّنة مؤقتًا لا يمسكها أحد)، مثل ISLC. يساعد ضد التقطّع في الألعاب عندما لا توجد ذاكرة حرة.", ja: "ISLC のように、スタンバイ リスト (誰も使っていないキャッシュ済みのファイル データ) を破棄します。空きメモリがないときのゲームのカクつきに効果があります。", pt: "Descarta a lista de espera (dados de arquivos em cache que ninguém usa), como o ISLC. Ajuda contra engasgos em jogos quando não há memória livre.", zh: "清空备用列表（无人持有的缓存文件数据），类似 ISLC。在没有可用内存时有助于缓解游戏卡顿。", es: "Vacía la lista en espera (datos de archivos en caché que nadie usa), como ISLC. Ayuda contra los tirones en juegos cuando no queda memoria libre.", de: "Leert die Standby-Liste (zwischengespeicherte Dateidaten, die niemand hält), wie ISLC. Hilft gegen Ruckeln in Spielen, wenn kein Speicher frei ist.", fr: "Vide la liste d’attente (données de fichiers en cache non utilisées), comme ISLC. Réduit les saccades dans les jeux lorsque la mémoire libre est épuisée.", tr: "ISLC gibi standby listesini (kimsenin kullanmadığı önbellek verisi) temizler. Boş bellek azaldığında oyun takılmalarını azaltabilir.", tw: "清空待命清單（無人持有的快取檔案資料），類似 ISLC。當可用記憶體不足時，有助於減少遊戲卡頓。", uk: "Скидає список standby (кеш файлів, який ніхто не утримує), як ISLC. Допомагає від ривків в іграх, коли немає вільної пам'яті.", it: "Svuota l'elenco di standby (dati di file in cache che nessuno usa), come ISLC. Aiuta contro gli scatti nei giochi quando non c'è memoria libera."),
            Id::MemAuto => t!("Панель topbar каждые 10 с проверяет память и сбрасывает кэш, если свободно меньше 5% (не меньше 512 МБ), а кэш больше 1 ГБ; не чаще раза в минуту.", "The topbar checks memory every 10 s and drops the cache when less than 5% (at least 512 MB) is free and the cache holds over 1 GB; at most once a minute.", ar: "يفحص topbar الذاكرة كل 10 ثوانٍ ويفرّغ ذاكرة التخزين المؤقت عندما تقل الذاكرة الحرة عن 5% (512 MB على الأقل) وتحتوي الذاكرة المؤقتة على أكثر من 1 GB؛ مرة واحدة في الدقيقة كحد أقصى.", ja: "topbar は 10 秒ごとにメモリを確認し、空きが 5% (最低 512 MB) 未満でキャッシュが 1 GB を超えているときにキャッシュを破棄します。最大で 1 分に 1 回です。", pt: "A topbar verifica a memória a cada 10 s e descarta o cache quando há menos de 5% livre (no mínimo 512 MB) e o cache passa de 1 GB; no máximo uma vez por minuto.", zh: "topbar 每 10 秒检查一次内存，当可用内存低于 5%（至少 512 MB）且缓存超过 1 GB 时清理缓存；每分钟最多一次。", es: "La topbar revisa la memoria cada 10 s y vacía la caché cuando queda libre menos del 5% (al menos 512 MB) y la caché ocupa más de 1 GB; como mucho una vez por minuto.", de: "topbar prüft alle 10 s den Speicher und leert den Cache, wenn weniger als 5 % (mindestens 512 MB) frei sind und der Cache über 1 GB groß ist; höchstens einmal pro Minute.", fr: "La topbar vérifie la mémoire toutes les 10 s et vide le cache lorsqu’il reste moins de 5 % de mémoire libre (au moins 512 Mo) et que le cache dépasse 1 Go ; au maximum une fois par minute.", tr: "topbar belleği 10 saniyede bir kontrol eder; boş alan %5'in (en az 512 MB) altındaysa ve önbellek 1 GB'ı aşıyorsa en fazla dakikada bir temizler.", tw: "topbar 每 10 秒檢查一次記憶體，當可用記憶體低於 5%（至少 512 MB）且快取超過 1 GB 時自動清除快取；每分鐘最多執行一次。", uk: "Панель topbar кожні 10 с перевіряє пам'ять і скидає кеш, якщо вільно менше 5% (щонайменше 512 МБ), а кеш перевищує 1 ГБ; не частіше разу на хвилину.", it: "La topbar controlla la memoria ogni 10 s e svuota la cache quando è libero meno del 5% (almeno 512 MB) e la cache supera 1 GB; al massimo una volta al minuto."),
            Id::Calm => t!("Программы, у которых свёрнуты все окна, переходят в режим эффективности, и при нехватке памяти Windows забирает её сначала у них. Развернули окно: сразу полная скорость. Не трогает то, что играет или записывает звук, занято работой или сидит только в трее.", "Programs with all windows minimized get efficiency mode, and when memory runs short Windows takes it from them first. Restore a window and the program is at full speed at once. Leaves alone what plays or records sound, is busy working, or sits only in the tray.", ar: "البرامج التي صُغّرت كل نوافذها تنتقل إلى وضع الكفاءة، وعند نقص الذاكرة يأخذها Windows منها أولًا. عند استعادة النافذة يعود البرنامج فورًا إلى سرعته الكاملة. لا يمس ما يشغّل الصوت أو يسجّله، أو المشغول بالعمل، أو الموجود في علبة النظام فقط.", ja: "すべてのウィンドウを最小化したプログラムは効率モードになり、メモリ不足時には Windows がそこから先にメモリを回収します。ウィンドウを元に戻すとすぐに通常の速度に戻ります。音声を再生・録音中、処理中、またはトレイだけにあるプログラムには影響しません。", pt: "Programas com todas as janelas minimizadas entram no modo de eficiência e, quando falta memória, o Windows a retira primeiro deles. Ao restaurar a janela, o programa volta na hora à velocidade total. Não mexe no que reproduz ou grava som, está ocupado ou fica só na bandeja.", zh: "所有窗口都已最小化的程序会进入效率模式，内存不足时 Windows 会先从它们那里回收内存。还原窗口后立即恢复全速。不影响正在播放或录制声音、正在忙碌或仅在托盘中的程序。", es: "Los programas con todas las ventanas minimizadas pasan al modo de eficiencia y, si falta memoria, Windows se la quita primero a ellos. Al restaurar la ventana vuelven al instante a toda velocidad. No toca lo que reproduce o graba sonido, está ocupado o solo está en la bandeja.", de: "Programme, deren Fenster alle minimiert sind, wechseln in den Effizienzmodus, und bei knappem Speicher nimmt Windows ihn zuerst von ihnen. Beim Wiederherstellen des Fensters läuft das Programm sofort wieder mit voller Geschwindigkeit. Unberührt bleibt, was Ton abspielt oder aufnimmt, beschäftigt ist oder nur im Infobereich sitzt.", fr: "Les programmes dont toutes les fenêtres sont réduites passent en mode efficacité et, si la mémoire manque, Windows la reprend d’abord chez eux. Dès qu’une fenêtre est restaurée, le programme retrouve sa pleine vitesse. Sans effet sur ce qui lit ou enregistre du son, travaille ou n’est que dans la zone de notification.", tr: "Tüm pencereleri simge durumuna küçültülmüş programlar verimlilik moduna geçer ve bellek azalınca Windows önce onlardan alır. Pencere geri açılınca program hemen tam hıza döner. Ses çalan veya kaydeden, yoğun çalışan ya da yalnızca tepside duran programlara dokunmaz.", tw: "所有視窗皆已最小化的程式會進入效率模式，記憶體不足時 Windows 會先從它們回收記憶體。還原視窗後立即恢復全速。不影響正在播放或錄製聲音、忙碌中或僅在系統匣中的程式。", uk: "Програми, у яких згорнуто всі вікна, переходять у режим ефективності, і за нестачі пам'яті Windows забирає її спершу в них. Розгорнули вікно: одразу повна швидкість. Не чіпає те, що відтворює чи записує звук, зайняте роботою або є лише в треї.", it: "I programmi con tutte le finestre ridotte a icona passano in modalità efficienza e, quando la memoria scarseggia, Windows la toglie prima a loro. Ripristina una finestra e il programma torna subito a piena velocità. Non tocca ciò che riproduce o registra audio, è impegnato a lavorare o sta solo nell'area di notifica."),
            Id::Shell => t!("Меню «Пуск» Windows, виджеты и Связь с телефоном не запускаются (их заменяет topbar). Уведомления и ввод текста не трогаются.", "The Windows Start menu, widgets and Phone Link do not start (topbar replaces them). Notifications and text input are not touched.", ar: "لا تبدأ قائمة ابدأ في Windows ولا الأدوات المصغّرة ولا Phone Link (يحل topbar محلها). لا يتم المساس بالإشعارات وإدخال النص.", ja: "Windows のスタート メニュー、ウィジェット、スマートフォン連携は起動しません (topbar が代わりを務めます)。通知とテキスト入力には影響しません。", pt: "O menu Iniciar do Windows, os widgets e o Phone Link não iniciam (a topbar os substitui). Notificações e entrada de texto não são afetadas.", zh: "Windows 开始菜单、小组件和手机连接不会启动（由 topbar 取代）。通知和文本输入不受影响。", es: "No se inician el menú Inicio de Windows, los widgets ni Vínculo móvil (la topbar los reemplaza). No se tocan las notificaciones ni la entrada de texto.", de: "Das Windows-Startmenü, Widgets und Phone Link starten nicht (topbar ersetzt sie). Benachrichtigungen und Texteingabe bleiben unberührt.", fr: "Le menu Démarrer de Windows, les widgets et Phone Link ne démarrent pas (la topbar les remplace). Les notifications et la saisie de texte ne sont pas affectées.", tr: "Windows Başlat menüsü, widget'lar ve Telefon Bağlantısı açılmaz (yerlerini topbar alır). Bildirimlere ve metin girişine dokunulmaz.", tw: "Windows 開始功能表、小工具與手機連結將不會啟動（由 topbar 取代）。通知與文字輸入不受影響。", uk: "Меню «Пуск» Windows, віджети та Зв'язок із телефоном не запускаються (їх замінює topbar). Сповіщення та введення тексту не зачіпаються.", it: "Il menu Start di Windows, i widget e Collegamento al telefono non si avviano (li sostituisce la topbar). Le notifiche e l'immissione di testo non vengono toccate."),
            Id::Updaters => t!("Отключает службы и задачи обновления Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom, OneDrive; раз в неделю winget обновляет все программы. Браузеры обновляются сами, как раньше.", "Disables updater services and tasks of Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom, OneDrive; winget updates every app once a week. Browsers keep updating themselves.", ar: "يعطّل خدمات ومهام محدّثات Adobe وMozilla وDropbox وCCleaner وOpera وApple وZoom وOneDrive؛ ويحدّث winget كل تطبيق مرة أسبوعيًا. وتواصل المتصفحات تحديث نفسها.", ja: "Adobe、Mozilla、Dropbox、CCleaner、Opera、Apple、Zoom、OneDrive のアップデーター サービスとタスクを無効にし、winget がすべてのアプリを週に 1 回更新します。ブラウザーは引き続き自動更新されます。", pt: "Desativa os serviços e tarefas de atualização de Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom e OneDrive; o winget atualiza todos os apps uma vez por semana. Os navegadores continuam se atualizando sozinhos.", zh: "禁用 Adobe、Mozilla、Dropbox、CCleaner、Opera、Apple、Zoom、OneDrive 的更新服务和任务；winget 每周更新一次所有应用。浏览器会自行更新。", es: "Desactiva los servicios y tareas de actualización de Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom y OneDrive; winget actualiza todas las apps una vez por semana. Los navegadores siguen actualizándose solos.", de: "Deaktiviert Updater-Dienste und -Aufgaben von Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom und OneDrive; winget aktualisiert alle Apps einmal pro Woche. Browser aktualisieren sich weiterhin selbst.", fr: "Désactive les services et tâches de mise à jour d’Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom et OneDrive ; winget met à jour chaque application une fois par semaine. Les navigateurs continuent à se mettre à jour eux-mêmes.", tr: "Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom ve OneDrive güncelleme hizmetleri/görevleri kapatılır; winget haftada bir tüm uygulamaları günceller. Tarayıcılar kendini güncellemeye devam eder.", tw: "停用 Adobe、Mozilla、Dropbox、CCleaner、Opera、Apple、Zoom、OneDrive 的更新服務與排程工作；改由 winget 每週統一更新所有應用程式。瀏覽器仍會自行更新。", uk: "Вимикає служби та завдання оновлення Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom, OneDrive; раз на тиждень winget оновлює всі програми. Браузери оновлюються самі, як раніше.", it: "Disabilita i servizi e le attività di aggiornamento di Adobe, Mozilla, Dropbox, CCleaner, Opera, Apple, Zoom, OneDrive; winget aggiorna tutte le app una volta alla settimana. I browser continuano ad aggiornarsi da soli."),
            Id::Defender => t!("Defender перестаёт проверять кэши cargo, rustup, npm, pip, NuGet, Gradle и библиотеки Steam/Epic, а также cargo.exe и rustc.exe. Сборка и загрузка игр быстрее, но эти папки не сканируются.", "Defender stops scanning the caches of cargo, rustup, npm, pip, NuGet, Gradle and the Steam/Epic libraries, and cargo.exe and rustc.exe. Builds and game loading get faster, but those folders are not scanned.", ar: "يتوقف Defender عن فحص ذاكرات cargo وrustup وnpm وpip وNuGet وGradle المؤقتة ومكتبات Steam/Epic، وcargo.exe وrustc.exe. يصبح البناء وتحميل الألعاب أسرع، لكن تلك المجلدات لا تُفحص.", ja: "Defender は cargo、rustup、npm、pip、NuGet、Gradle、Steam/Epic ライブラリのキャッシュと、cargo.exe および rustc.exe のスキャンを停止します。ビルドとゲームの読み込みが速くなりますが、これらのフォルダーはスキャンされません。", pt: "O Defender deixa de verificar os caches de cargo, rustup, npm, pip, NuGet, Gradle e as bibliotecas do Steam/Epic, além de cargo.exe e rustc.exe. Compilações e carregamento de jogos ficam mais rápidos, mas essas pastas não são verificadas.", zh: "Defender 将不再扫描 cargo、rustup、npm、pip、NuGet、Gradle 的缓存以及 Steam/Epic 库，还有 cargo.exe 和 rustc.exe。编译和游戏加载会更快，但这些文件夹不会被扫描。", es: "Defender deja de analizar las cachés de cargo, rustup, npm, pip, NuGet y Gradle, las bibliotecas de Steam/Epic, y cargo.exe y rustc.exe. Las compilaciones y la carga de juegos se aceleran, pero esas carpetas no se analizan.", de: "Defender prüft die Caches von cargo, rustup, npm, pip, NuGet und Gradle sowie die Steam-/Epic-Bibliotheken und cargo.exe und rustc.exe nicht mehr. Builds und das Laden von Spielen werden schneller, aber diese Ordner werden nicht gescannt.", fr: "Defender cesse d’analyser les caches de cargo, rustup, npm, pip, NuGet et Gradle, les bibliothèques Steam/Epic, ainsi que cargo.exe et rustc.exe. Les compilations et le chargement des jeux sont plus rapides, mais ces dossiers ne sont plus analysés.", tr: "Defender; cargo, rustup, npm, pip, NuGet, Gradle önbelleklerini, Steam/Epic kitaplıklarını ve cargo.exe/rustc.exe dosyalarını taramaz. Derleme ve oyun açılışı hızlanabilir ama bu konumlar taranmaz.", tw: "Defender 將停止掃描 cargo、rustup、npm、pip、NuGet、Gradle 的快取、Steam/Epic 遊戲庫，以及 cargo.exe 與 rustc.exe。編譯與遊戲載入速度會更快，但這些資料夾將不會被掃描。", uk: "Defender перестає перевіряти кеші cargo, rustup, npm, pip, NuGet, Gradle і бібліотеки Steam/Epic, а також cargo.exe і rustc.exe. Збірка та запуск ігор прискорюються, але ці теки не скануються.", it: "Defender smette di analizzare le cache di cargo, rustup, npm, pip, NuGet, Gradle e le librerie di Steam/Epic, oltre a cargo.exe e rustc.exe. Le build e il caricamento dei giochi diventano più veloci, ma quelle cartelle non vengono analizzate."),
            Id::Ntfs => t!("NTFS не пишет время последнего доступа при каждом чтении и не создаёт короткие имена 8.3. Действует после перезагрузки.", "NTFS stops writing the last-access time on every read and creating 8.3 short names. Takes effect after a reboot.", ar: "يتوقف NTFS عن كتابة وقت آخر وصول عند كل قراءة وإنشاء أسماء قصيرة 8.3. ويسري بعد إعادة التشغيل.", ja: "NTFS は読み取りのたびに最終アクセス日時を書き込むことと、8.3 形式の短い名前の作成をやめます。再起動後に有効になります。", pt: "O NTFS para de gravar o horário do último acesso a cada leitura e de criar nomes curtos 8.3. Vale após reiniciar.", zh: "NTFS 不再在每次读取时写入最后访问时间，也不再创建 8.3 短名称。重启后生效。", es: "NTFS deja de escribir la hora del último acceso en cada lectura y de crear nombres cortos 8.3. Surte efecto tras reiniciar.", de: "NTFS schreibt bei jedem Lesen nicht mehr den Zeitstempel des letzten Zugriffs und erstellt keine 8.3-Kurznamen. Wirksam nach einem Neustart.", fr: "NTFS cesse d’écrire la date de dernier accès à chaque lecture et de créer des noms courts 8.3. La modification prend effet après redémarrage.", tr: "NTFS her okumada son erişim tarihini yazmayı ve 8.3 kısa adlarını oluşturmayı bırakır. Yeniden başlatınca uygulanır.", tw: "NTFS 將停止在每次讀取時寫入最後存取時間，也不再建立 8.3 短檔名。重新啟動後生效。", uk: "NTFS не записує час останнього доступу під час кожного читання і не створює короткі імена 8.3. Набуде чинності після перезавантаження.", it: "NTFS smette di scrivere la data di ultimo accesso a ogni lettura e di creare i nomi brevi 8.3. Ha effetto dopo un riavvio."),
            Id::Dns => t!("Около 170 рекламных и следящих доменов ведут в никуда через файл hosts (домены Microsoft не трогаются).", "About 170 ad and tracker domains lead nowhere through the hosts file (Microsoft domains are left alone).", ar: "نحو 170 نطاق إعلانات وتتبّع لا تؤدي إلى أي مكان عبر ملف hosts (تُترك نطاقات Microsoft وشأنها).", ja: "約 170 の広告・トラッカーのドメインを hosts ファイルで無効化します (Microsoft のドメインは対象外)。", pt: "Cerca de 170 domínios de anúncios e rastreadores não levam a lugar nenhum pelo arquivo hosts (domínios da Microsoft são preservados).", zh: "hosts 文件让约 170 个广告和跟踪域名无法访问（Microsoft 域名保持原样）。", es: "Unos 170 dominios de anuncios y rastreadores dejan de llevar a ninguna parte mediante el archivo hosts (los dominios de Microsoft no se tocan).", de: "Etwa 170 Werbe- und Tracker-Domains führen über die hosts-Datei ins Leere (Microsoft-Domains bleiben unberührt).", fr: "Environ 170 domaines publicitaires et de suivi sont redirigés vers nulle part via le fichier hosts (les domaines Microsoft ne sont pas concernés).", tr: "Yaklaşık 170 reklam/izleme alan adı hosts dosyasıyla engellenir (Microsoft alan adlarına dokunulmaz).", tw: "透過 hosts 檔案阻斷約 170 個廣告與追蹤網域（Microsoft 網域保留不動）。", uk: "Близько 170 рекламних і трекінгових доменів спрямовуються в нікуди через файл hosts (домени Microsoft не змінюються).", it: "Circa 170 domini di pubblicità e tracciamento non portano da nessuna parte grazie al file hosts (i domini Microsoft non vengono toccati)."),
            Id::Background => t!("Приложения Store не работают в фоне (закрытые не присылают уведомлений), Windows не раздаёт обновления другим компьютерам через ваш интернет, программы автозагрузки стартуют без задержки ~10 с. Плановые проверки Defender идут с низким приоритетом.", "Store apps stay out of the background (closed ones send no notifications), Windows does not share updates with other PCs over your connection, startup apps start without the ~10 s delay. Defender's scheduled scans run at low priority.", ar: "تبقى تطبيقات المتجر خارج الخلفية (المغلقة لا ترسل إشعارات)، ولا يشارك Windows التحديثات مع أجهزة كمبيوتر أخرى عبر اتصالك، وتبدأ تطبيقات بدء التشغيل دون تأخير ~10 s. وتعمل فحوص Defender المجدولة بأولوية منخفضة.", ja: "ストア アプリをバックグラウンドで実行せず (閉じたアプリは通知を送りません)、Windows は回線経由で他の PC と更新を共有せず、スタートアップ アプリは約 10 秒の遅延なしで起動します。Defender の定期スキャンは低い優先度で実行されます。", pt: "Apps da Store ficam fora do segundo plano (os fechados não enviam notificações), o Windows não compartilha atualizações com outros PCs pela sua conexão e os apps de inicialização abrem sem o atraso de ~10 s. As verificações agendadas do Defender rodam com baixa prioridade.", zh: "商店应用不在后台运行（已关闭的应用不发送通知），Windows 不通过你的网络向其他电脑分享更新，启动应用不再延迟约 10 秒。Defender 计划扫描以低优先级运行。", es: "Las apps de la Store no quedan en segundo plano (las cerradas no envían notificaciones), Windows no comparte actualizaciones con otros PC a través de tu conexión y las apps de inicio arrancan sin la espera de ~10 s. Los análisis programados de Defender se ejecutan con prioridad baja.", de: "Store-Apps bleiben aus dem Hintergrund heraus (geschlossene senden keine Benachrichtigungen), Windows gibt Updates nicht über Ihre Verbindung an andere PCs weiter, Autostart-Apps starten ohne die Verzögerung von ca. 10 s. Geplante Defender-Scans laufen mit niedriger Priorität.", fr: "Les applications du Store restent hors arrière-plan (les applications fermées n’envoient plus de notifications), Windows ne partage pas les mises à jour avec d’autres PC via votre connexion et les applications de démarrage se lancent sans délai d’environ 10 s. Les analyses planifiées de Defender s’exécutent en priorité basse.", tr: "Store uygulamaları arka planda çalışmaz (kapalıyken bildirim göndermez), Windows bağlantını başka bilgisayarlara güncelleme dağıtmak için kullanmaz, başlangıç uygulamaları yaklaşık 10 saniye beklemeden açılır. Defender'ın zamanlanmış taramaları düşük öncelikle çalışır.", tw: "Microsoft Store 應用程式不在背景執行（關閉後不傳送通知）、Windows 不透過您的網路向其他電腦分享更新，且開機啟動應用程式不再延遲約 10 秒。Defender 排程掃描以低優先順序執行。", uk: "Програми Store не працюють у фоні (закриті не надсилають сповіщень), Windows не роздає оновлення іншим комп'ютерам через ваш інтернет, програми автозавантаження стартують без затримки ~10 с. Планові перевірки Defender йдуть з низьким пріоритетом.", it: "Le app dello Store restano fuori dal background (quelle chiuse non inviano notifiche), Windows non condivide gli aggiornamenti con altri PC tramite la tua connessione, le app di avvio partono senza il ritardo di ~10 s. Le analisi pianificate di Defender vengono eseguite a bassa priorità."),
            Id::Vbs => t!("Игры обычно на 5–10% быстрее, но защита ядра от вредоносных драйверов слабее (и Credential Guard, если он был). После перезагрузки. Не действует, если VBS закреплён в UEFI.", "Games are usually 5-10% faster, but the kernel is less protected from malicious drivers (and Credential Guard is off, if it was on). After a reboot. Has no effect when VBS is locked in UEFI.", ar: "عادة ما تكون الألعاب أسرع بنسبة 5-10%، لكن النواة أقل حماية من برامج التشغيل الضارة (وCredential Guard متوقف، إن كان يعمل). بعد إعادة التشغيل. ولا أثر له عندما يكون VBS مقفلًا في UEFI.", ja: "ゲームは通常 5～10% 速くなりますが、悪意のあるドライバーからのカーネル保護は弱くなります (Credential Guard も無効)。再起動後に有効。UEFI で VBS がロックされている場合は効果がありません。", pt: "Jogos costumam ficar 5-10% mais rápidos, mas o kernel fica menos protegido contra drivers maliciosos (e o Credential Guard é desligado, se estava ativo). Após reiniciar. Sem efeito se o VBS estiver travado na UEFI.", zh: "游戏通常快 5-10%，但内核对恶意驱动的防护变弱（若启用了 Credential Guard 也会关闭）。重启后生效。若 VBS 在 UEFI 中锁定则无效。", es: "Los juegos suelen ir un 5-10 % más rápido, pero el kernel queda menos protegido frente a controladores maliciosos (y Credential Guard se desactiva, si estaba activo). Tras reiniciar. No tiene efecto si VBS está bloqueado en la UEFI.", de: "Spiele sind meist 5–10 % schneller, aber der Kernel ist weniger gegen schädliche Treiber geschützt (und Credential Guard ist aus, falls es an war). Nach einem Neustart. Ohne Wirkung, wenn VBS in UEFI gesperrt ist.", fr: "Les jeux sont généralement 5 à 10 % plus rapides, mais le noyau est moins protégé contre les pilotes malveillants (et Credential Guard est désactivé s’il était actif). Prend effet après redémarrage. Sans effet si VBS est verrouillé dans l’UEFI.", tr: "Oyunlar genelde %5-10 hızlanır; fakat çekirdek kötü amaçlı sürücülere karşı daha az korunur (açıksa Credential Guard da kapanır). Yeniden başlatınca uygulanır. VBS UEFI'de kilitliyse etkisi yoktur.", tw: "遊戲效能通常可提升 5–10%，但核心對惡意驅動程式的防護會降低（若原本有開啟 Credential Guard 也會一併關閉）。重新啟動後生效。若 UEFI 中已鎖定 VBS 則無效。", uk: "Ігри зазвичай на 5–10% швидші, але захист ядра від шкідливих драйверів слабший (і Credential Guard вимкнено, якщо він був увімкнений). Після перезавантаження. Не діє, якщо VBS закріплено в UEFI.", it: "Di solito i giochi sono più veloci del 5-10%, ma il kernel è meno protetto dai driver dannosi (e Credential Guard viene disattivato, se era attivo). Dopo un riavvio. Non ha effetto quando VBS è bloccato in UEFI."),
        }
    }
    fn debloat_group(self) -> Option<&'static str> {
        matches!(self, Id::Updaters | Id::Defender | Id::Ntfs | Id::Dns | Id::Background | Id::Vbs).then(|| self.key())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    On,
    AlreadySet, // всё уже так настроено, но не нами: файла отмены нет, выключать нечего
    Off,
    Busy,
    Info(String),        // разовое действие: что сейчас
    Unavailable(String), // почему нельзя
}

static BUSY: Mutex<Vec<Id>> = Mutex::new(vec![]);
static DONE: Mutex<Vec<String>> = Mutex::new(vec![]);

pub fn take_done() -> Vec<String> {
    std::mem::take(&mut *DONE.lock().unwrap())
}

fn program_files() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into()))
}

pub(super) fn program_data() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into()))
}

fn topbar_installed() -> bool {
    program_files().join(r"topbar\topbar.exe").is_file()
}

/// debloat.exe: установленный плагин или копия рядом с диспетчером (её кладёт установщик).
fn debloat_exe() -> Option<PathBuf> {
    let near = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("debloat.exe")));
    [Some(program_files().join(r"debloat\debloat.exe")), near].into_iter().flatten().find(|p| p.is_file())
}

fn debloat_applied(group: &str) -> bool {
    program_data().join("winrust-debloat").join(format!("undo-{group}.txt")).is_file()
}

fn is_profile(id: Id) -> bool {
    matches!(id, Id::Game | Id::Work)
}

/// Профили «Игра» и «Работа» делят один файл отмены и взаимно исключают друг друга.
fn is_busy_for(busy: &[Id], id: Id) -> bool {
    busy.iter().any(|&x| x == id || (is_profile(x) && is_profile(id)))
}

fn busy_err() -> String {
    t!("уже выполняется", "already running", ar: "يعمل بالفعل", ja: "すでに実行中", pt: "já em execução", zh: "已在运行", es: "ya está en marcha", de: "läuft bereits", fr: "déjà en cours d’exécution", tr: "zaten çalışıyor", tw: "已在執行中", uk: "уже виконується", it: "già in esecuzione").into()
}

pub fn state(id: Id, is_admin: bool) -> State {
    if is_busy_for(&BUSY.lock().unwrap_or_else(|e| e.into_inner()), id) {
        return State::Busy;
    }
    if !is_admin {
        return State::Unavailable(t!("нужен администратор", "administrator needed", ar: "يلزم المسؤول", ja: "管理者権限が必要です", pt: "requer administrador", zh: "需要管理员权限", es: "se necesita administrador", de: "Administrator erforderlich", fr: "droits d’administrateur requis", tr: "yönetici izni gerekiyor", tw: "需要系統管理員權限", uk: "потрібен адміністратор", it: "serve l'amministratore").into());
    }
    let on = |b: bool| if b { State::On } else { State::Off };
    match id {
        Id::Game | Id::Work => on(active_profile() == Some(id)),
        Id::MemNow => match winrust_common::mem::lists() {
            Some(l) => State::Info(tf!("свободно {}, кэш {}", "free {}, cache {}", ar: "حر {}، مخزن مؤقت {}", ja: "空き {}、キャッシュ {}", pt: "livre {}, cache {}", zh: "可用 {}，缓存 {}", es: "libre {}, caché {}", de: "frei {}, Cache {}", fr: "libre {}, cache {}", tr: "boş {}, önbellek {}", tw: "可用 {}，快取 {}", uk: "вільно {}, кеш {}", it: "liberi {}, cache {}", crate::ui::fmt_mem(l.free), crate::ui::fmt_mem(l.standby))),
            None => State::Unavailable(t!("нет права SeProfileSingleProcess", "no SeProfileSingleProcess right", ar: "لا يوجد حق SeProfileSingleProcess", ja: "SeProfileSingleProcess 権限がありません", pt: "sem o direito SeProfileSingleProcess", zh: "缺少 SeProfileSingleProcess 权限", es: "falta el privilegio SeProfileSingleProcess", de: "Recht SeProfileSingleProcess fehlt", fr: "droit SeProfileSingleProcess manquant", tr: "SeProfileSingleProcess yetkisi yok", tw: "缺少 SeProfileSingleProcess 權限", uk: "немає права SeProfileSingleProcess", it: "manca il diritto SeProfileSingleProcess").into()),
        },
        Id::MemAuto | Id::Calm if !topbar_installed() => State::Unavailable(t!("нужна панель topbar", "needs the topbar", ar: "يحتاج topbar", ja: "topbar が必要です", pt: "requer a topbar", zh: "需要 topbar", es: "necesita la topbar", de: "erfordert topbar", fr: "nécessite la topbar", tr: "topbar gerekiyor", tw: "需要 topbar", uk: "потрібна панель topbar", it: "richiede la topbar").into()),
        Id::MemAuto => on(winrust_common::mem::auto_on()),
        Id::Calm => on(winrust_common::calm::auto_on()),
        // blocked while the bar was there: it must be possible to switch that off
        Id::Shell if !topbar_installed() && !shell_any_blocked() => State::Unavailable(t!("нужна панель topbar (без неё не будет меню «Пуск»)", "needs the topbar (no Start menu without it)", ar: "يحتاج topbar (لا قائمة ابدأ بدونه)", ja: "topbar が必要です (なければスタート メニューがありません)", pt: "requer a topbar (sem ela não há menu Iniciar)", zh: "需要 topbar（没有它就没有开始菜单）", es: "necesita la topbar (sin ella no hay menú Inicio)", de: "erfordert topbar (ohne sie gibt es kein Startmenü)", fr: "nécessite la topbar (sans elle, le menu Démarrer est indisponible)", tr: "topbar gerekiyor (onsuz Başlat menüsü yok)", tw: "需要 topbar（否則將沒有開始功能表）", uk: "потрібна панель topbar (без неї не буде меню «Пуск»)", it: "richiede la topbar (senza non c'è il menu Start)").into()),
        Id::Shell => on(shell_blocked() || (!topbar_installed() && shell_any_blocked())),
        // still "on" while an undo file exists, so that it can be turned off
        Id::Defender if !debloat_applied("defender") && !winrust_common::svc::exists("WinDefend") => State::Unavailable(t!("Microsoft Defender не установлен", "Microsoft Defender is not installed", ar: "Microsoft Defender غير مثبّت", ja: "Microsoft Defender がインストールされていません", pt: "o Microsoft Defender não está instalado", zh: "未安装 Microsoft Defender", es: "Microsoft Defender no está instalado", de: "Microsoft Defender ist nicht installiert", fr: "Microsoft Defender n’est pas installé", tr: "Microsoft Defender yüklü değil", tw: "未安裝 Microsoft Defender", uk: "Microsoft Defender не встановлено", it: "Microsoft Defender non è installato").into()),
        _ => match (id.debloat_group(), debloat_exe()) {
            (Some(g), Some(_)) if !debloat_applied(g) && winrust_common::tweaks::already_set(g) => State::AlreadySet,
            (Some(g), Some(_)) => on(debloat_applied(g)),
            _ => State::Unavailable(t!("нет debloat.exe (переустановите диспетчер задач)", "no debloat.exe (reinstall the task manager)", ar: "لا يوجد debloat.exe (أعد تثبيت إدارة المهام)", ja: "debloat.exe がありません (タスク マネージャーを再インストールしてください)", pt: "sem debloat.exe (reinstale o gerenciador de tarefas)", zh: "找不到 debloat.exe（请重新安装任务管理器）", es: "falta debloat.exe (reinstala el administrador de tareas)", de: "debloat.exe fehlt (Task-Manager neu installieren)", fr: "debloat.exe introuvable (réinstallez le Gestionnaire des tâches)", tr: "debloat.exe yok (Görev Yöneticisi'ni yeniden yükle)", tw: "找不到 debloat.exe（請重新安裝工作管理員）", uk: "немає debloat.exe (перевстановіть диспетчер завдань)", it: "debloat.exe mancante (reinstalla Gestione attività)").into()),
        },
    }
}

/// Запускает включение/выключение в фоне. Err — сразу понятно, что нельзя (текст для подсказки).
pub fn start(id: Id, on: bool, donors: Vec<u32>) -> Result<(), String> {
    match state(id, true) {
        State::Busy => return Err(busy_err()),
        State::Unavailable(why) => return Err(why),
        State::AlreadySet => return Err(t!("уже настроено не здесь: менять и отменять нечего", "already set, but not from here: nothing to change or undo", ar: "مضبوط بالفعل، لكن ليس من هنا: لا شيء لتغييره أو التراجع عنه", ja: "ここ以外ですでに設定済みです: 変更や取り消しは不要です", pt: "já definido, mas não por aqui: nada a alterar ou desfazer", zh: "已在别处设置：没有可更改或撤销的内容", es: "ya establecido, pero no desde aquí: nada que cambiar ni deshacer", de: "bereits gesetzt, aber nicht von hier: nichts zu ändern oder rückgängig zu machen", fr: "déjà configuré, mais pas depuis ici : rien à modifier ni à annuler", tr: "zaten ayarlı, ancak buradan değil: değiştirilecek veya geri alınacak bir şey yok", tw: "已在別處設定：沒有可變更或還原的內容", uk: "уже налаштовано не тут: змінювати й скасовувати нічого", it: "già impostato, ma non da qui: niente da modificare o annullare").into()),
        _ => {}
    }
    if id == Id::MemNow && !on {
        return Err(t!("это разовое действие: выключать нечего", "a one-time action: nothing to disable", ar: "إجراء لمرة واحدة: لا شيء لتعطيله", ja: "一度きりの操作です: 無効にするものはありません", pt: "uma ação única: nada a desativar", zh: "一次性操作：没有可禁用的项目", es: "es una acción única: no hay nada que deshabilitar", de: "eine einmalige Aktion: nichts zu deaktivieren", fr: "action ponctuelle : rien à désactiver", tr: "tek seferlik işlem: devre dışı bırakılacak bir şey yok", tw: "一次性動作：無可停用的項目", uk: "це одноразова дія: вимикати нічого", it: "azione una tantum: niente da disabilitare").into());
    }
    {
        let mut busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        if is_busy_for(&busy, id) {
            return Err(busy_err());
        }
        busy.push(id);
    }
    std::thread::spawn(move || {
        let r = run(id, on, &donors);
        BUSY.lock().unwrap_or_else(|e| e.into_inner()).retain(|&x| x != id);
        let head = id.title();
        DONE.lock().unwrap_or_else(|e| e.into_inner()).push(match r {
            Ok(msg) => format!("{head}: {msg}"),
            Err(e) => tf!("{head}: ошибка — {e}", "{head}: error - {e}", ar: "{head}: خطأ - {e}", ja: "{head}: エラー - {e}", pt: "{head}: erro - {e}", zh: "{head}：错误——{e}", es: "{head}: error: {e}", de: "{head}: Fehler - {e}", fr: "{head} : erreur — {e}", tr: "{head}: hata - {e}", tw: "{head}：錯誤——{e}", uk: "{head}: помилка — {e}", it: "{head}: errore - {e}"),
        });
    });
    Ok(())
}

fn run(id: Id, on: bool, donors: &[u32]) -> Result<String, String> {
    match id {
        Id::Game | Id::Work if on => profile_on(id, donors),
        Id::Game | Id::Work => profile_off(donors),
        Id::MemNow => {
            let before = winrust_common::mem::lists();
            winrust_common::mem::purge_standby().map_err(|st| tf!("NTSTATUS 0x{:08X}", "NTSTATUS 0x{:08X}", ar: "NTSTATUS 0x{:08X}", ja: "NTSTATUS 0x{:08X}", pt: "NTSTATUS 0x{:08X}", zh: "NTSTATUS 0x{:08X}", es: "NTSTATUS 0x{:08X}", fr: "NTSTATUS 0x{ :08X}", tw: "NTSTATUS 0x{:08X}", uk: "NTSTATUS 0x{:08X}", it: "NTSTATUS 0x{:08X}", st as u32))?;
            let freed = match (before, winrust_common::mem::lists()) {
                (Some(a), Some(b)) => b.free.saturating_sub(a.free),
                _ => 0,
            };
            Ok(tf!("освобождено {}", "{} freed", ar: "تم تحرير {}", ja: "{} 解放", pt: "{} liberados", zh: "已释放 {}", es: "{} liberados", de: "{} freigegeben", fr: "{} libérés", tr: "{} boşaltıldı", tw: "已釋放 {}", uk: "звільнено {}", it: "{} liberati", crate::ui::fmt_mem(freed)))
        }
        Id::MemAuto | Id::Calm => {
            let f = if id == Id::Calm { winrust_common::calm::auto_file() } else { winrust_common::mem::auto_file() }.ok_or("ProgramData?")?;
            if on {
                fs::create_dir_all(f.parent().unwrap()).and_then(|_| fs::write(&f, "1")).map_err(|e| e.to_string())?;
                Ok(t!("включено (работает, пока запущена панель)", "on (works while the bar runs)", ar: "يعمل (أثناء عمل الشريط)", ja: "オン (バーの実行中に動作)", pt: "ligado (funciona enquanto a barra estiver em execução)", zh: "开（仅在 topbar 运行时有效）", es: "activado (funciona mientras la barra esté en marcha)", de: "an (wirkt, solange die Leiste läuft)", fr: "activé (fonctionne tant que la barre est active)", tr: "açık (çubuk çalışırken etkili)", tw: "開啟（於 topbar 執行期間生效）", uk: "увімкнено (працює, поки запущена панель)", it: "attivo (funziona mentre la barra è in esecuzione)").into())
            } else {
                let _ = fs::remove_file(&f);
                if id == Id::Calm {
                    winrust_common::calm::wake_all(); // the bar may not be running
                }
                Ok(t!("выключено", "off", ar: "إيقاف", ja: "オフ", pt: "desligado", zh: "关", es: "desactivado", de: "aus", fr: "désactivé", tr: "kapalı", tw: "關閉", uk: "вимкнено", it: "disattivato").into())
            }
        }
        Id::Shell => shell_set(on),
        _ => {
            let exe = debloat_exe().ok_or("debloat.exe")?;
            let g = id.debloat_group().unwrap();
            let o = Command::new(&exe).args([if on { "--apply" } else { "--undo" }, g]).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
            if o.status.success() {
                Ok(if on { t!("включено", "on", ar: "تشغيل", ja: "オン", pt: "ligado", zh: "开", es: "activado", de: "an", fr: "activé", tr: "açık", tw: "開啟", uk: "увімкнено", it: "attivo") } else { t!("возвращено как было", "restored", ar: "تمت الاستعادة", ja: "復元しました", pt: "restaurado", zh: "已恢复", es: "restaurado", de: "wiederhergestellt", fr: "restauré", tr: "geri yüklendi", tw: "已還原", uk: "повернуто як було", it: "ripristinato") }.into())
            } else {
                let err = String::from_utf8_lossy(&o.stderr);
                Err(err.lines().last().unwrap_or("debloat").to_string())
            }
        }
    }
}

/// Возвращает всё включённое здесь (удаление диспетчера). Синхронно; список ошибок.
pub fn undo_all() -> Vec<String> {
    let mut errs = vec![];
    for id in ALL {
        let applied = match id {
            Id::Game => active_profile() == Some(Id::Game),
            Id::Work => active_profile() == Some(Id::Work),
            Id::MemNow => false, // очистка — разовое действие
            Id::MemAuto => winrust_common::mem::auto_on(),
            Id::Calm => winrust_common::calm::auto_on(),
            Id::Shell => shell_any_blocked(),
            _ => id.debloat_group().is_some_and(debloat_applied),
        };
        if applied {
            let donors = if is_profile(id) { donor_pids() } else { vec![] };
            if let Err(e) = run(id, false, &donors) {
                errs.push(format!("{}: {e}", id.title()));
            }
        }
    }
    errs
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use super::profiles::{GAME_PROCS, WORK_PROCS, admin_owned, profile_text};

    #[test]
    fn profile_file_round_trip() {
        let t = "game\nsvc|wuauserv\nrun|\"C:\\Users\\a\\OneDrive.exe\" /background\nsvc|BITS\n";
        let (id, svcs, runs) = parse_profile(t).unwrap();
        assert_eq!(id, Id::Game);
        assert_eq!(svcs, ["wuauserv", "BITS"]);
        assert_eq!(runs, ["\"C:\\Users\\a\\OneDrive.exe\" /background"]);
        assert_eq!(parse_profile("junk\n"), None);
        assert_eq!(parse_profile(""), None);
        let written = profile_text(Id::Work, &["BITS"], &["\"a.exe\"".into()]);
        assert_eq!(parse_profile(&written), Some((Id::Work, vec!["BITS".into()], vec!["\"a.exe\"".into()])));
        assert!(!admin_owned(Path::new(r"C:\no such file")));
    }

    #[test]
    fn keys_round_trip_and_lists_are_lower_case() {
        for id in ALL {
            assert_eq!(Id::from_key(id.key()), Some(id));
            assert!(!id.title().is_empty() && !id.desc().is_empty());
        }
        for (p, _) in GAME_PROCS.iter().chain(WORK_PROCS) {
            assert_eq!(*p, p.to_lowercase(), "имена процессов сравниваются в нижнем регистре");
        }
        assert!(shell::ours(r"C:\WINDOWS\System32\systray.exe") && !shell::ours("cmd.exe /c exit"));
    }

    #[test]
    fn needs_admin_without_it() {
        assert!(matches!(state(Id::Game, false), State::Unavailable(_)));
    }

    #[test]
    fn profile_busy_is_mutually_exclusive() {
        for id in ALL {
            assert!(!is_busy_for(&[], id));
        }
        assert!(is_busy_for(&[Id::Game], Id::Game));
        assert!(is_busy_for(&[Id::Game], Id::Work));
        assert!(!is_busy_for(&[Id::Game], Id::MemNow));
        assert!(!is_busy_for(&[Id::Game], Id::Shell));

        assert!(is_busy_for(&[Id::Work], Id::Work));
        assert!(is_busy_for(&[Id::Work], Id::Game));
        assert!(!is_busy_for(&[Id::Work], Id::Dns));

        assert!(is_busy_for(&[Id::Shell], Id::Shell));
        assert!(!is_busy_for(&[Id::Shell], Id::Game));
        assert!(!is_busy_for(&[Id::Shell], Id::Work));
    }
}
