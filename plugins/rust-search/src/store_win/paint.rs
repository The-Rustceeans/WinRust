use super::*;

/// A soft colour per mod for its icon tile, picked from its name.
fn tile(name: &str) -> Rgb {
    const T: [Rgb; 6] = [(0xE8, 0x5D, 0x75), (0x4F, 0x8D, 0xF7), (0x2E, 0xB8, 0x8A), (0xF2, 0x9E, 0x38), (0x9B, 0x6B, 0xF2), (0x1F, 0xB2, 0xC9)];
    T[name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as usize % T.len()]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

pub(super) unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc0 = BeginPaint(h, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let dc = CreateCompatibleDC(dc0);
    let bmp = CreateCompatibleBitmap(dc0, rc.right, rc.bottom);
    let old = SelectObject(dc, bmp);
    draw(dc, rc.right, rc.bottom);
    BitBlt(dc0, 0, 0, rc.right, rc.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}

unsafe fn draw(dc: HDC, w: i32, hgt: i32) {
    let (scale, fonts, hover, tab, filter, scroll, busy, local) = ss(|s| (s.scale, s.fonts.clone(), s.hover, s.tab, s.filter.clone(), s.scroll, s.busy.clone(), s.local.clone()));
    if fonts.len() < 7 {
        return;
    }
    let p = |v: i32| (v as f32 * scale).round() as i32;
    let rect = |(l, t, r, b): (i32, i32, i32, i32)| RECT { left: p(l), top: p(t), right: p(r), bottom: p(b) };
    let (bg, txt, dim, acc, line) = (c_bg(), c_text(), c_dim(), c_accent(), c_border());
    let card_bg = mix(bg, line, 0.38);
    SetBkMode(dc, TRANSPARENT as i32);
    fill(dc, 0, 0, w, hgt, bg);
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let rr = |g: *mut GpGraphics, (l, t, r, b): (i32, i32, i32, i32), rad: i32, c: Rgb| round_rect(g, p(l) as f32, p(t) as f32, (p(r) - p(l)) as f32, (p(b) - p(t)) as f32, p(rad) as f32, c);

    let all: Vec<(Entry, bool)> = ss(|s| s.list.clone().flatten().unwrap_or_default());
    let counts = [all.len(), all.iter().filter(|x| x.1).count(), all.iter().filter(|x| mods::installed(&x.0.file)).count() + local.len()];

    // the grid first, clipped to its area
    let vis = shown();
    GdipDeleteGraphics(g); // first: deleting it restores the DC, which would drop the clip set below
    let saved = SaveDC(dc);
    IntersectClipRect(dc, 0, p(GRID_TOP - 4), w, p(SH - FOOT_H));
    let state = ss(|s| s.list.as_ref().map(|l| l.is_some()));
    let centre = rect((SIDE, GRID_TOP + 60, SW - SIDE, GRID_TOP + 120));
    match state {
        None => text(dc, fonts[F_NAME], dim, centre, t!("Загружаем каталог…", "Loading the catalog…", ar: "جارٍ تحميل الدليل…", ja: "カタログを読み込み中…", pt: "Carregando o catálogo…", zh: "正在加载目录…", es: "Cargando el catálogo…", de: "Katalog wird geladen …", fr: "Chargement du catalogue…", tr: "Katalog yükleniyor…", tw: "正在載入目錄…", uk: "Завантаження каталогу…", it: "Caricamento del catalogo…"), DT_SINGLELINE | DT_VCENTER | DT_CENTER),
        Some(false) => text(dc, fonts[F_NAME], dim, centre, t!("Нет связи с GitHub. Установленные моды продолжают работать", "No connection to GitHub. Installed mods keep working", ar: "لا اتصال بـGitHub. تستمر الإضافات المثبتة في العمل", ja: "GitHub に接続できません。インストール済みの MOD は動作します", pt: "Sem conexão com o GitHub. Os mods instalados continuam funcionando", zh: "无法连接 GitHub。已安装的模组仍可使用", es: "Sin conexión con GitHub. Los mods instalados siguen funcionando", de: "Keine Verbindung zu GitHub. Installierte Mods funktionieren weiter", fr: "Aucune connexion à GitHub. Les mods installés continuent de fonctionner.", tr: "GitHub bağlantısı yok. Kurulu modlar çalışmaya devam eder", tw: "無法連線至 GitHub。已安裝的模組仍可正常運作", uk: "Немає зв'язку з GitHub. Встановлені моди продовжують працювати", it: "Nessuna connessione a GitHub. Le mod installate continuano a funzionare"), DT_SINGLELINE | DT_VCENTER | DT_CENTER),
        Some(true) if all.is_empty() && vis.is_empty() => {
            text(dc, fonts[F_NAME], txt, centre, t!("В магазине пока нет модов", "No mods in the store yet", ar: "لا توجد إضافات في المتجر بعد", ja: "ストアにはまだ MOD がありません", pt: "Ainda não há mods na loja", zh: "商店里还没有模组", es: "Todavía no hay mods en la tienda", de: "Noch keine Mods im Store", fr: "Aucun mod dans la boutique pour le moment", tr: "Mağazada henüz mod yok", tw: "商店中尚無模組", uk: "У крамниці поки немає модів", it: "Ancora nessuna mod nello store"), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
            text(dc, fonts[F_BODY], dim, rect((SIDE, GRID_TOP + 120, SW - SIDE, GRID_TOP + 150)), t!("Сделайте первый: «Сделать свой мод» внизу — после проверки модератором он появится у всех", "Make the first one: \"Make your own mod\" below — once a moderator checks it, everyone gets it", ar: "أنشئ الأولى: \"إنشاء إضافتك الخاصة\" أدناه — بعد أن يفحصها مشرف، يحصل عليها الجميع", ja: "最初の MOD を作りましょう: 下の「自分の MOD を作る」— モデレーターの確認後、全員に届きます", pt: "Crie o primeiro: \"Criar seu mod\" abaixo — depois que um moderador verificar, todos recebem", zh: "来做第一个吧：点下方的“制作自己的模组”——审核通过后所有人都能用上", es: "Crea el primero con «Crea tu propio mod» aquí abajo: cuando un moderador lo revise, les llegará a todos", de: "Erstellen Sie den ersten: „Eigenen Mod erstellen“ unten — sobald ein Moderator ihn geprüft hat, bekommen ihn alle", fr: "Soyez le premier : « Créez votre propre mod » ci-dessous. Après vérification par un modérateur, il sera accessible à tous.", tr: "İlkini sen yap: aşağıdaki \"Kendi modunu yap\" seçeneğine bak; moderatör onaylayınca herkese açılır", tw: "製作第一個模組：按一下下方的「製作自己的模組」；經審核員審查後，大家都能使用", uk: "Створіть перший: «Створити власний мод» унизу — після перевірки модератором він з'явиться в усіх", it: "Crea la prima: \"Crea la tua mod\" qui sotto — quando un moderatore la verifica, arriva a tutti"), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        }
        Some(true) if vis.is_empty() => text(dc, fonts[F_NAME], dim, centre, t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何項目", ko: "검색 결과가 없습니다", uk: "Нічого не знайдено", it: "Nessun risultato"), DT_SINGLELINE | DT_VCENTER | DT_CENTER),
        _ => {}
    }
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetClipRectI(g, 0, p(GRID_TOP - 4), w, p(SH - FOOT_H) - p(GRID_TOP - 4), CombineModeReplace);
    for (k, row) in vis.iter().enumerate() {
        let r = card_rect(k, scroll);
        if r.3 < GRID_TOP - 4 || r.1 > SH - FOOT_H {
            continue;
        }
        let hot = matches!(hover, Some(Hit::Card(x) | Hit::Button(x)) if x == k);
        rr(g, r, 16, if hot { mix(card_bg, txt, 0.06) } else { card_bg });
        // icon tile
        let tl = (r.0 + 18, r.1 + 18, r.0 + 70, r.1 + 70);
        let i = match *row {
            Row::Mod(i) => i,
            Row::Local(li) => {
                // a mod added by hand: its own name and file, a "Local mod" mark, no catalog details or button
                let l = &local[li];
                let badge = (r.2 - 18 - 128, r.1 + 18, r.2 - 18, r.1 + 44);
                rr(g, tl, 14, tile(&l.name));
                rr(g, badge, 13, mix(card_bg, txt, 0.08));
                text(dc, fonts[F_ICON], (255, 255, 255), rect(tl), if l.script { "\u{E943}" } else { "\u{EA86}" }, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
                text(dc, fonts[F_SMALL], dim, rect(badge), t!("Локальный мод", "Local mod", ar: "تعديل محلي", ja: "ローカル MOD", pt: "Mod local", zh: "本地模组", es: "Mod local", de: "Lokaler Mod", fr: "Mod local", tr: "Yerel mod", tw: "本機模組", uk: "Локальний мод", it: "Mod locale"), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
                text(dc, fonts[F_NAME], txt, rect((r.0 + 86, r.1 + 18, badge.0 - 10, r.1 + 44)), &l.name, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                text(dc, fonts[F_SMALL], dim, rect((r.0 + 86, r.1 + 46, r.2 - 18, r.1 + 68)), &l.file, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                text(dc, fonts[F_BODY], mix(dim, txt, 0.25), rect((r.0 + 18, r.1 + 82, r.2 - 18, r.3 - 18)), t!("Добавлен вручную в папку модов", "Added by hand to the mods folder", ar: "أُضيفت يدويًا إلى مجلد الإضافات", ja: "MOD フォルダーに手動で追加", pt: "Adicionado à mão na pasta de mods", zh: "手动放入模组文件夹", es: "Añadido a mano a la carpeta de mods", de: "Von Hand in den Mods-Ordner gelegt", fr: "Ajouté à la main dans le dossier des mods", tr: "Mod klasörüne elle eklendi", tw: "手動放入模組資料夾", uk: "Додано вручну до теки модів", it: "Aggiunta a mano nella cartella delle mod"), DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
                continue;
            }
        };
        let (e, ok) = &all[i];
        let inst = mods::installed(&e.file);
        rr(g, tl, 14, tile(&e.name));
        let script = e.file.ends_with(".rhai");
        // badge
        let (bt, bc, bb) = if *ok {
            (t!("✓ Проверено", "✓ Checked", ar: "✓ فُحصت", ja: "✓ 確認済み", pt: "✓ Verificado", zh: "✓ 已审核", es: "✓ Revisado", de: "✓ Geprüft", fr: "✓ Vérifié", tr: "✓ Kontrol edildi", tw: "✓ 已審核", uk: "✓ Перевірено", it: "✓ Verificata"), acc, mix(card_bg, acc, 0.2))
        } else {
            (t!("Не проверено", "Not checked", ar: "لم تُفحص", ja: "未確認", pt: "Não verificado", zh: "未审核", es: "Sin revisar", de: "Nicht geprüft", fr: "Non vérifié", tr: "Kontrol edilmedi", tw: "未審核", uk: "Не перевірено", it: "Non verificata"), dim, mix(card_bg, txt, 0.08))
        };
        let badge = (r.2 - 18 - 128, r.1 + 18, r.2 - 18, r.1 + 44);
        rr(g, badge, 13, bb);
        // button
        let b = button_rect(r);
        let bhot = hover == Some(Hit::Button(k));
        let doing = busy.as_deref() == Some(e.file.as_str());
        let (fill_c, label, lc) = if doing {
            (mix(card_bg, txt, 0.1), t!("Загрузка…", "Downloading…", ar: "جارٍ التنزيل…", ja: "ダウンロード中…", pt: "Baixando…", zh: "下载中…", es: "Descargando…", de: "Wird heruntergeladen …", fr: "Téléchargement…", tr: "İndiriliyor…", tw: "正在下載…", uk: "Завантаження…", it: "Download…"), dim)
        } else if inst {
            (if bhot { mix(card_bg, (0xE8, 0x11, 0x23), 0.35) } else { mix(card_bg, txt, 0.1) }, t!("Удалить", "Remove", ar: "إزالة", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", uk: "Видалити", it: "Rimuovi"), txt)
        } else {
            (if bhot { mix(acc, txt, 0.18) } else { acc }, t!("Установить", "Install", ar: "تثبيت", ja: "インストール", pt: "Instalar", zh: "安装", es: "Instalar", de: "Installieren", fr: "Installer", tr: "Yükle", tw: "安裝", ko: "설치", uk: "Установити", it: "Installa"), bg)
        };
        rr(g, b, 17, fill_c);
        text(dc, fonts[F_ICON], (255, 255, 255), rect(tl), if script { "\u{E943}" } else { "\u{EA86}" }, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        text(dc, fonts[F_SMALL], bc, rect(badge), bt, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        text(dc, fonts[F_BUTTON], lc, rect(b), label, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        text(dc, fonts[F_NAME], txt, rect((r.0 + 86, r.1 + 18, badge.0 - 10, r.1 + 44)), &e.name, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        let kind = if script { t!("Скрипт", "Script", ar: "برنامج نصي", ja: "スクリプト", pt: "Script", zh: "脚本", es: "Script", de: "Skript", tr: "Betik", tw: "指令碼", uk: "Скрипт", it: "Script") } else { t!("Команды", "Commands", ar: "الأوامر", ja: "コマンド", pt: "Comandos", zh: "命令", es: "Comandos", de: "Befehle", fr: "Commandes", tr: "Komutlar", tw: "命令", uk: "Команди", it: "Comandi") };
        let by = if e.author.is_empty() { kind.to_string() } else { tf!("{kind}  ·  {}", "{kind}  ·  {}", ar: "{kind}  ·  {}", ja: "{kind}  ·  {}", pt: "{kind}  ·  {}", zh: "{kind}  ·  {}", es: "{kind}  ·  {}", tr: "{kind} · {}", tw: "{kind}  ·  {}", uk: "{kind}  ·  {}", it: "{kind}  ·  {}", e.author) };
        text(dc, fonts[F_SMALL], dim, rect((r.0 + 86, r.1 + 46, r.2 - 18, r.1 + 68)), &by, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        text(dc, fonts[F_BODY], mix(dim, txt, 0.25), rect((r.0 + 18, r.1 + 82, r.2 - 18, b.1 - 6)), &e.desc, DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
        let tools = if inst { tools_of(*row) } else { None };
        let mut free = b.0 - 10;
        if let Some(c) = &tools {
            for (n, (glyph, hit, show)) in [("\u{E9D9}", Hit::Logs(k), true), ("\u{E713}", Hit::Settings(k), c.settings_file().exists())].into_iter().enumerate() {
                if !show {
                    continue;
                }
                let tr = tool_rect(r, n as i32);
                rr(g, tr, 17, if hover == Some(hit) { mix(card_bg, txt, 0.18) } else { mix(card_bg, txt, 0.08) });
                text(dc, fonts[F_GLYPH], txt, rect(tr), glyph, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
                free = tr.0 - 10;
            }
        }
        if inst {
            text(dc, fonts[F_SMALL], acc, rect((r.0 + 18, b.1, free, b.3)), &format!("\u{25CF}  {}", t!("Установлен", "Installed", ar: "المثبتة", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", uk: "Установлено", it: "Installata")), DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        }
    }
    // scrollbar
    let ms = max_scroll(vis.len());
    if ms > 0 {
        let (top, bot) = (GRID_TOP, SH - FOOT_H - 8);
        let span = bot - top;
        let th = (span * span / (span + ms)).max(40);
        let y = top + (span - th) * scroll / ms;
        rr(g, (SW - 12, y, SW - 7, y + th), 3, mix(bg, txt, 0.25));
    }
    GdipDeleteGraphics(g);
    RestoreDC(dc, saved);

    // the header and the footer go over the grid on their own background: GDI text ignores the clip while GDI+ draws
    fill(dc, 0, 0, w, p(GRID_TOP - 4), bg);
    fill(dc, 0, p(SH - FOOT_H), w, hgt, bg);
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    // title bar
    text(dc, fonts[F_GLYPH], acc, rect((SIDE - 14, 0, SIDE + 10, TITLE_H)), "\u{E719}", DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    text(dc, fonts[F_SMALL], dim, rect((SIDE + 16, 0, SW / 2, TITLE_H)), "WinRust", DT_SINGLELINE | DT_VCENTER);
    if hover == Some(Hit::Close) {
        fill(dc, p(SW - 46), 0, p(SW), p(TITLE_H), (0xE8, 0x11, 0x23));
    } else if hover == Some(Hit::Min) {
        fill(dc, p(SW - 92), 0, p(SW - 46), p(TITLE_H), c_sel());
    }
    text(dc, fonts[F_GLYPH], txt, rect((SW - 92, 0, SW - 46, TITLE_H)), "\u{E921}", DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    text(dc, fonts[F_GLYPH], txt, rect((SW - 46, 0, SW, TITLE_H)), "\u{E8BB}", DT_SINGLELINE | DT_VCENTER | DT_CENTER);

    // header
    text(dc, fonts[F_TITLE], txt, rect((SIDE, 50, SW - 340, 92)), t!("Магазин модов", "Mod store", ar: "متجر الإضافات", ja: "MOD ストア", pt: "Loja de mods", zh: "模组商店", es: "Tienda de mods", de: "Mod-Store", fr: "Boutique de mods", tr: "Mod mağazası", tw: "模組商店", uk: "Магазин модів", it: "Store delle mod"), DT_SINGLELINE | DT_VCENTER);
    text(dc, fonts[F_BODY], dim, rect((SIDE, 92, SW - 340, 116)), t!("Фишки от сообщества WinRust. ✓ — проверено и подписано модератором", "Features made by the WinRust community. ✓ means checked and signed by a moderator", ar: "ميزات من مجتمع WinRust. تعني ✓ أنها فُحصت ووُقّعت من مشرف", ja: "WinRust コミュニティ製の機能。✓ はモデレーターが確認・署名済み", pt: "Recursos feitos pela comunidade da WinRust. ✓ = verificado e assinado por um moderador", zh: "WinRust 社区制作的功能。✓ 表示已由审核员审核并签名", es: "Funciones creadas por la comunidad de WinRust. ✓ significa revisado y firmado por un moderador", de: "Funktionen aus der WinRust-Community. ✓ bedeutet: von einem Moderator geprüft und signiert", fr: "Fonctionnalités créées par la communauté WinRust. ✓ indique qu’elles ont été vérifiées et signées par un modérateur", tr: "WinRust topluluğunun yaptığı özellikler. ✓ işareti moderatörün kontrol edip imzaladığını gösterir", tw: "WinRust 社群製作的功能。✓ 代表已經過審核員審查並簽章", uk: "Фішки від спільноти WinRust. ✓ — перевірено й підписано модератором", it: "Funzionalità create dalla community di WinRust. ✓ significa verificata e firmata da un moderatore"), DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);

    // search box: typing anywhere filters
    let sb = (SW - SIDE - 280, 62, SW - SIDE, 102);
    rr(g, sb, 20, if hover == Some(Hit::Search) || !filter.is_empty() { c_sel() } else { c_menu_bg() });
    text(dc, fonts[F_GLYPH], dim, rect((sb.0 + 14, sb.1, sb.0 + 40, sb.3)), "\u{E721}", DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    let (st_text, st_col) = if filter.is_empty() { (t!("Поиск модов", "Search mods", ar: "البحث في الإضافات", ja: "MOD を検索", pt: "Pesquisar mods", zh: "搜索模组", es: "Buscar mods", de: "Mods suchen", fr: "Rechercher des mods", tr: "Mod ara", tw: "搜尋模組", uk: "Пошук модів", it: "Cerca mod").to_string(), c_faint()) } else { (format!("{filter}\u{2502}"), txt) };
    text(dc, fonts[F_BODY], st_col, rect((sb.0 + 46, sb.1, sb.2 - 14, sb.3)), &st_text, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);

    // tabs with counts
    let names = [t!("Все", "All", ar: "الكل", ja: "すべて", pt: "Todos", zh: "全部", es: "Todos", de: "Alle", fr: "Tout", tr: "Tümü", tw: "全部", uk: "Усі", it: "Tutte"), t!("✓ Проверенные", "✓ Checked", ar: "✓ فُحصت", ja: "✓ 確認済み", pt: "✓ Verificados", zh: "✓ 已审核", es: "✓ Revisado", de: "✓ Geprüfte", fr: "✓ Vérifié", tr: "✓ Kontrol edildi", tw: "✓ 已審核", uk: "✓ Перевірені", it: "✓ Verificata"), t!("Установленные", "Installed", ar: "المثبتة", ja: "インストール済み", pt: "Instalados", zh: "已安装", es: "Instalado", de: "Installierte", fr: "Installé", tr: "Yüklü", tw: "已安裝", uk: "Установлені", it: "Installata")];
    for i in 0..3u8 {
        let l = SIDE + i as i32 * (TAB_W + 10);
        let r = (l, 130, l + TAB_W, 166);
        let on = tab == i;
        rr(g, r, 18, if on { acc } else if hover == Some(Hit::Tab(i)) { c_sel() } else { c_menu_bg() });
        text(dc, fonts[F_BUTTON], if on { bg } else { txt }, rect(r), &format!("{}  {}", names[i as usize], counts[i as usize]), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    }

    GdipDeleteGraphics(g);


    // footer
    fill(dc, p(SIDE), p(SH - FOOT_H), p(SW - SIDE), p(SH - FOOT_H) + 1, line);
    for (hit, glyph, label, l, r) in [

        (Hit::Folder, "\u{E838}", t!("Папка модов", "Mods folder", ar: "مجلد الإضافات", ja: "MOD フォルダー", pt: "Pasta de mods", zh: "模组文件夹", es: "Carpeta de mods", de: "Mods-Ordner", fr: "Dossier des mods", tr: "Mod klasörü", tw: "模組資料夾", uk: "Тека модів", it: "Cartella delle mod"), SIDE, SIDE + 160),
        (Hit::Howto, "\u{E897}", t!("Как писать моды", "How to write mods", ar: "كيفية كتابة الإضافات", ja: "MOD の書き方", pt: "Como escrever mods", zh: "如何编写模组", es: "Cómo escribir mods", de: "So schreibt man Mods", fr: "Comment créer des mods", tr: "Mod yazma rehberi", tw: "如何編寫模組", uk: "Як писати моди", it: "Come scrivere le mod"), SIDE + 172, SIDE + 380),
        (Hit::NewMod, "\u{E70F}", t!("Новый мод", "New mod", ar: "إضافة جديدة", ja: "新しい MOD", pt: "Novo mod", zh: "新建模组", es: "Nuevo mod", de: "Neuer Mod", fr: "Nouveau mod", tr: "Yeni mod", tw: "新增模組", uk: "Новий мод", it: "Nuova mod"), SIDE + 392, SIDE + 560),
        (Hit::Issue, "\u{E9CE}", t!("Сообщить о проблеме", "Report an issue", ar: "الإبلاغ عن مشكلة", ja: "問題を報告", pt: "Reportar um problema", zh: "报告问题", cs: "Nahlásit problém", es: "Informar de un problema", de: "Problem melden", fr: "Signaler un problème", tr: "Sorun bildir", tw: "回報問題", ko: "문제 신고", uk: "Повідомити про проблему", it: "Segnala un problema"), SIDE + 572, SIDE + 760),
    ] {
        let c = if hover == Some(hit) { acc } else { dim };
        text(dc, fonts[F_GLYPH], c, rect((l, SH - FOOT_H, l + 22, SH)), glyph, DT_SINGLELINE | DT_VCENTER);
        text(dc, fonts[F_BODY], c, rect((l + 26, SH - FOOT_H, r, SH)), label, DT_SINGLELINE | DT_VCENTER);
    }
    if !all.is_empty() || !local.is_empty() {
        let n = tf!("Модов: {}  ·  установлено: {}", "{} mods  ·  {} installed", ar: "{} إضافة  ·  {} مثبتة", ja: "MOD {} 個  ·  インストール済み {} 個", pt: "{} mods  ·  {} instalados", zh: "{} 个模组  ·  已安装 {} 个", es: "{} mods  ·  {} instalados", de: "{} Mods  ·  {} installiert", fr: "{} mods  ·  {} installés", tr: "{} mod · {} yüklü", tw: "{} 個模組  ·  已安裝 {} 個", uk: "Модів: {}  ·  встановлено: {}", it: "{} mod  ·  {} installate", all.len() + local.len(), counts[2]);
        text(dc, fonts[F_SMALL], c_faint(), rect((SW / 2, SH - FOOT_H, SW - SIDE, SH)), &n, DT_SINGLELINE | DT_VCENTER | DT_RIGHT);
    }
}

