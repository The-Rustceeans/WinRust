use crate::*;

pub(crate) unsafe fn paint(h: HWND) {
    ensure_icons(h);
    let v = st(|s| View {
        scale: s.scale,
        fonts: s.fonts,
        text: s.text.clone(),
        rows: s.results.iter().enumerate().skip(s.top).take(MAX_ROWS).map(|(i, p)| {
            let (a, mut b) = if s.run { run_labels(p, s.run_src.get(i).copied()) } else { labels(p) };
            if !s.run && winrust_common::search::is_pinned(&s.pins, p) {
                b = format!("{}  \u{00B7}  {b}", winrust_common::t!("Закреплено", "Pinned", ar: "المثبتة", ja: "ピン留め済み", pt: "Fixado", zh: "已置顶", es: "Fijado", de: "Angeheftet", fr: "Épinglé", tr: "Sabitlendi", tw: "已置頂", ko: "고정됨", uk: "Закріплено", pl: "Przypięte"));
            }
            (a, b, s.icons.get(p).copied().unwrap_or(0), quick::split(p).map_or(String::new(), |q| q.2.to_string()))
        }).collect(),
        total: s.results.len(),
        sel_f: s.sel_f,
        caret: s.caret,
            cursor: s.cursor(),
            range: s.range(),
            offset: s.edit.offset,
            composing: s.edit.composing.as_ref().map_or(0..0, |c| c.shown.clone()),
            history: if s.run { Vec::new() } else { s.edit.history.clone() },
        renaming: s.rename.is_some(),
        menu: s.menu.as_ref().map(|m| {
            let (l, t, ..) = menu_rect(s, m);
            (l, t, m.hot, m.len)
        }),
        menu_items: s.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default(),
        menu_pinned: !s.run && s.menu.as_ref().is_some_and(|m| start_pinned(&m.path)),
        menu_search_pinned: !s.run && s.menu.as_ref().is_some_and(|m| winrust_common::search::is_pinned(&s.pins, &m.path)),
        purge: purge_view(s),
        run: s.run,
        recent: s.recent,
    });
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(h, &mut rc);
    let (w, hgt) = (rc.right, rc.bottom);
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, w, hgt);
    let old = SelectObject(mem, bmp);
    draw(mem, w, hgt, &v);
    BitBlt(dc, 0, 0, w, hgt, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(h, &ps);
}

pub(crate) unsafe fn fill(dc: HDC, l: i32, t: i32, r: i32, b: i32, c: Rgb) {
    let br = CreateSolidBrush(rgb(c));
    FillRect(dc, &RECT { left: l, top: t, right: r, bottom: b }, br);
    DeleteObject(br);
}

pub(crate) unsafe fn round_rect(g: *mut GpGraphics, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) {
    let r = if style().square() { 0.5 } else { r }; // a hair of a radius: zero-size arcs would drop the whole shape
    let mut path: *mut GpPath = null_mut();
    GdipCreatePath(FillModeAlternate, &mut path);
    let d = r * 2.0;
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    let mut b: *mut GpSolidFill = null_mut();
    GdipCreateSolidFill(argb(c), &mut b);
    GdipFillPath(g, b as *mut GpBrush, path);
    GdipDeleteBrush(b as *mut GpBrush);
    GdipDeletePath(path);
}

pub(crate) unsafe fn text(dc: HDC, font: isize, c: Rgb, mut r: RECT, s: &str, flags: u32) {
    let w: Vec<u16> = s.encode_utf16().collect();
    let old = SelectObject(dc, font as _);
    SetTextColor(dc, rgb(c));
    DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, flags | DT_NOPREFIX);
    SelectObject(dc, old);
}

pub(crate) unsafe fn draw(dc: HDC, w: i32, hgt: i32, v: &View) {
    let s = v.scale;
    let p = |x: i32| (x as f32 * s).round() as i32;
    SetBkMode(dc, TRANSPARENT as i32);
    fill(dc, 0, 0, w, hgt, c_bg());

    let top = if v.history.is_empty() { 0 } else { p(editor::HISTORY_H) };
    let (rows_top, row_h) = (top + p(INPUT_H + PAD), ROW_H as f32 * s);
    let nrows = v.rows.len();

    // anti-aliased shapes first, then text on top
    let mut g: *mut GpGraphics = null_mut();
    GdipCreateFromHDC(dc, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let outline = cr(mixc(pal().bg, pal().text, if style().light() { 0.31 } else { 0.37 }));
    round_rect(g, 0., 0., w as f32, hgt as f32, RADIUS as f32 * s, outline);
    round_rect(g, 1., 1., (w - 2) as f32, (hgt - 2) as f32, (RADIUS as f32 * s - 1.).max(1.), c_bg());
    for i in 0..v.history.len() {
        let rc = chip(i, v.history.len(), s);
        round_rect(g, rc.left as f32, rc.top as f32, (rc.right - rc.left) as f32, (rc.bottom - rc.top) as f32, 12. * s, c_sel());
    }
    if nrows > 0 && v.purge.is_none() {
        let y = rows_top as f32 + v.sel_f * row_h;
        round_rect(g, p(PAD) as f32, y + 2.0 * s, (w - 2 * p(PAD)) as f32, row_h - 4.0 * s, 10.0 * s, c_sel());
        round_rect(g, p(PAD + 4) as f32, y + row_h / 2.0 - 10.0 * s, 3.0 * s, 20.0 * s, 1.5 * s, c_accent());
    }
    GdipDeleteGraphics(g);

    // input row
    for (i, item) in v.history.iter().enumerate() {
        let mut rc = chip(i, v.history.len(), s);
        InflateRect(&mut rc, -p(8), 0);
        text(dc, v.fonts[F_PATH], c_text(), rc, item, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    let mid = top + p(INPUT_H) / 2;
    let (glyph, gc) = if v.run { ("\u{E756}", c_accent()) } else { ("\u{E721}", c_dim()) }; // Run mode: a prompt, not a magnifier
    text(dc, v.fonts[F_ICON], gc, RECT { left: p(22), top: mid - p(14), right: p(52), bottom: mid + p(14) }, glyph, DT_SINGLELINE | DT_VCENTER);
    let area = RECT { left: p(58), top: mid - p(18), right: w - p(24), bottom: mid + p(18) };
    let shown = String::from_utf16_lossy(&v.text);
    if v.text.is_empty() {
        let hint = if v.run { winrust_common::t!("Программа, папка, документ или сайт", "Type a program, folder, document or website", ja: "プログラム、フォルダー、ドキュメント、Web サイトを入力", pt: "Digite um programa, pasta, documento ou site", zh: "键入程序、文件夹、文档或网站", es: "Escribe un programa, carpeta, documento o sitio web", de: "Programm, Ordner, Dokument oder Website eingeben", fr: "Saisissez le nom d’un programme, dossier, document ou site web", tr: "Program, klasör, belge veya web sitesi yaz", tw: "輸入程式、資料夾、文件或網站", ko: "프로그램, 폴더, 문서 또는 웹사이트 입력", uk: "Програма, тека, документ або сайт", ar: "اكتب برنامجًا أو مجلدًا أو مستندًا أو موقعًا إلكترونيًا", pl: "Wpisz program, folder, dokument lub stronę") } else { winrust_common::t!("Файлы, приложения, команды  ·  mods — магазин модов", "Files, apps, commands  ·  mods opens the mod store", ja: "ファイル、アプリ、コマンド  ·  mods で MOD ストア", pt: "Arquivos, apps, comandos  ·  mods abre a loja de mods", zh: "文件、应用、命令  ·  输入 mods 打开模组商店", es: "Archivos, apps, comandos  ·  «mods» abre la tienda de mods", de: "Dateien, Apps, Befehle  ·  mods öffnet den Mod-Store", fr: "Fichiers, applications, commandes · « mods » ouvre la boutique de mods", tr: "Dosyalar, uygulamalar, komutlar · mod mağazası için mods yazın", tw: "檔案、應用程式、命令  ·  輸入 mods 開啟模組商店", ko: "파일, 앱, 명령어 · mods 입력 시 모드 스토어 열기", uk: "Файли, програми, команди  ·  mods — магазин модів", ar: "الملفات والتطبيقات والأوامر  ·  يفتح mods متجر الإضافات", pl: "Pliki, aplikacje, polecenia  ·  mods otwiera sklep z modami") };
        text(dc, v.fonts[F_INPUT], c_faint(), area, hint, DT_SINGLELINE | DT_VCENTER);
    } else {
        let widths = editor::positions(dc, v.fonts[F_INPUT], &v.text);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, area.left, area.top, area.right, area.bottom);
        let origin = area.left - v.offset;
        if !v.range.is_empty() {
            fill(
                dc,
                origin + widths[v.range.start],
                mid - p(14),
                origin + widths[v.range.end],
                mid + p(14),
                cr(mixc(pal().bg, pal().accent, 0.36)),
            );
        }
        text(dc, v.fonts[F_INPUT], c_text(), RECT { left: origin, ..area }, &shown, DT_SINGLELINE | DT_VCENTER | DT_NOCLIP);
        if !v.run && !v.renaming {
            let count = completion(&shown);
            if count > 0 {
                text(dc, v.fonts[F_INPUT], c_faint(), RECT { left: origin + widths[v.text.len()] + p(4), ..area }, &")".repeat(count), DT_SINGLELINE | DT_VCENTER);
            }
        }
        if !v.composing.is_empty() {
            fill(dc, origin + widths[v.composing.start], mid + p(14), origin + widths[v.composing.end], mid + p(15), c_text()); // underlined until confirmed
        }
        let at = origin + widths[v.cursor];
        if v.caret && v.range.is_empty() {
            fill(dc, at, mid - p(13), at + p(2), mid + p(13), c_accent());
        }
        RestoreDC(dc, saved);
    }
    if v.text.is_empty() && v.caret {
        fill(dc, p(58), mid - p(13), p(58) + p(2), mid + p(13), c_accent());
    }

    if !v.text.is_empty() || v.purge.is_some() || nrows > 0 {
        fill(dc, p(PAD + 6), top+p(INPUT_H) - 1, w - p(PAD + 6), top+p(INPUT_H), c_border()); // separator
    }
    if let Some(pv) = &v.purge {
        return draw_purge(dc, w, v, pv);
    }
    if nrows == 0 {
        if !v.text.is_empty() {
            text(dc, v.fonts[F_NAME], c_dim(), RECT { left: 0, top: rows_top, right: w, bottom: rows_top + row_h as i32 }, winrust_common::t!("Нет результатов", "No results", ar: "لا توجد نتائج", ja: "結果なし", pt: "Nada encontrado", zh: "无结果", es: "Sin resultados", de: "Keine Ergebnisse", fr: "Aucun résultat", tr: "Sonuç yok", tw: "無結果", ko: "검색 결과가 없습니다", uk: "Немає результатів", pl: "Brak wyników"), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        }
        return;
    }

    for (i, (name, sub, icon, glyph)) in v.rows.iter().enumerate() {
        let y0 = rows_top + (i as f32 * row_h) as i32;
        let isz = p(28);
        if !glyph.is_empty() {
            text(dc, v.fonts[F_ICON], c_accent(), RECT { left: p(PAD + 16), top: y0, right: p(PAD + 16) + isz, bottom: y0 + row_h as i32 }, glyph, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
        } else if *icon != 0 {
            DrawIconEx(dc, p(PAD + 16), y0 + (row_h as i32 - isz) / 2, *icon as _, isz, isz, 0, null_mut(), DI_NORMAL);
        }
        let (left, right) = (p(PAD + 16 + 28 + 14), w - p(PAD + 14));
        text(dc, v.fonts[F_NAME], c_text(), RECT { left, top: y0 + p(7), right, bottom: y0 + p(29) }, name, DT_SINGLELINE | DT_END_ELLIPSIS);
        text(dc, v.fonts[F_PATH], c_dim(), RECT { left, top: y0 + p(29), right, bottom: y0 + p(47) }, sub, DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    let foot_y = rows_top + (nrows as f32 * row_h) as i32;
    let more = if v.total > nrows { format!("   \u{2022}   {}", if v.recent { items_text(v.total) } else { results_text(v.total) }) } else { String::new() };
    text(
        dc,
        v.fonts[F_HINT],
        c_faint(),
        RECT { left: p(PAD + 16), top: foot_y + p(4), right: w - p(PAD + 14), bottom: foot_y + p(FOOT_H) },
        &if v.run {
            winrust_common::t!("\u{21B5} выполнить     Ctrl+Shift+\u{21B5} от администратора     Tab дополнить     Esc закрыть", "\u{21B5} run     Ctrl+Shift+\u{21B5} as administrator     Tab complete     Esc close", ar: "↵ تشغيل     Ctrl+Shift+↵ كمسؤول     Tab إكمال     Esc إغلاق", ja: "\u{21B5} 実行     Ctrl+Shift+\u{21B5} 管理者として実行     Tab 補完     Esc 閉じる", pt: "\u{21B5} executar     Ctrl+Shift+\u{21B5} como administrador     Tab completar     Esc fechar", zh: "↵ 运行     Ctrl+Shift+↵ 以管理员身份运行     Tab 补全     Esc 关闭", es: "\u{21B5} ejecutar     Ctrl+Shift+\u{21B5} como administrador     Tab completar     Esc cerrar", de: "↵ ausführen     Strg+Umschalt+↵ als Administrator     Tab vervollständigen     Esc schließen", fr: "↵ exécuter     Ctrl+Shift+↵ en tant qu’administrateur     Tab compléter     Esc fermer", tr: "↵ çalıştır     Ctrl+Shift+↵ yönetici olarak     Tab tamamla     Esc kapat", tw: "↵ 執行     Ctrl+Shift+↵ 以系統管理員身分執行     Tab 自動完成     Esc 關閉", uk: "\u{21B5} виконати     Ctrl+Shift+\u{21B5} від адміністратора     Tab доповнити     Esc закрити", pl: "\u{21B5} uruchom     Ctrl+Shift+\u{21B5} jako administrator     Tab uzupełnij     Esc zamknij").to_string()
        } else if v.renaming {
            winrust_common::t!("Новое имя     ↵ переименовать     Esc отмена", "Type the new name     \u{21B5} rename     Esc cancel", ar: "اكتب الاسم الجديد     ↵ إعادة التسمية     Esc إلغاء", ja: "新しい名前     ↵ 名前の変更     Esc キャンセル", pt: "Novo nome     ↵ renomear     Esc cancelar", zh: "新名称     ↵ 重命名     Esc 取消", es: "Escribe el nombre nuevo     \u{21B5} cambiar nombre     Esc cancelar", de: "Neuen Namen eingeben     ↵ umbenennen     Esc abbrechen", fr: "Saisissez le nouveau nom     ↵ renommer     Esc annuler", tr: "Yeni adı yaz     ↵ yeniden adlandır     Esc iptal", tw: "輸入新名稱     ↵ 重新命名     Esc 取消", uk: "Введіть нову назву     \u{21B5} перейменувати     Esc скасувати", pl: "Wpisz nową nazwę     \u{21B5} zmień nazwę     Esc anuluj").to_string()
        } else {
            let hint: String = winrust_common::tf!("\u{2191}\u{2193} выбор     \u{21B5} открыть     Ctrl+\u{21B5} папка     ПКМ меню     Esc закрыть{}", "\u{2191}\u{2193} select     \u{21B5} open     Ctrl+\u{21B5} folder     Right-click menu     Esc close{}", ar: "↑↓ تحديد     ↵ فتح     Ctrl+↵ مجلد     النقر بزر الماوس الأيمن للقائمة     Esc إغلاق{}", ja: "\u{2191}\u{2193} 選択     \u{21B5} 開く     Ctrl+\u{21B5} フォルダー     右クリック メニュー     Esc 閉じる{}", pt: "\u{2191}\u{2193} selecionar     \u{21B5} abrir     Ctrl+\u{21B5} pasta     Menu do botão direito     Esc fechar{}", zh: "\u{2191}\u{2193} 选择     \u{21B5} 打开     Ctrl+\u{21B5} 文件夹     右键菜单     Esc 关闭{}", es: "\u{2191}\u{2193} seleccionar     \u{21B5} abrir     Ctrl+\u{21B5} carpeta     Clic derecho: menú     Esc cerrar{}", de: "↑↓ auswählen     ↵ öffnen     Strg+↵ Ordner     Rechtsklick Menü     Esc schließen{}", fr: "↑↓ sélectionner     ↵ ouvrir     Ctrl+↵ dossier     menu clic droit     Esc fermer{}", tr: "↑↓ seç     ↵ aç     Ctrl+↵ klasör     Sağ tık menüsü     Esc kapat{}", tw: "\u{2191}\u{2193} 選擇     \u{21B5} 開啟     Ctrl+\u{21B5} 資料夾     右鍵選單     Esc 關閉{}", uk: "\u{2191}\u{2193} вибір     \u{21B5} відкрити     Ctrl+\u{21B5} тека     ПКМ меню     Esc закрити{}", pl: "\u{2191}\u{2193} wybierz     \u{21B5} otwórz     Ctrl+\u{21B5} folder     Prawy przycisk: menu     Esc zamknij{}", more);
            if v.recent {
                format!("{}   \u{00B7}   {hint}", winrust_common::t!("Недавние", "Recent", ar: "الأخيرة", ja: "最近", pt: "Recentes", zh: "最近打开", es: "Recientes", de: "Zuletzt geöffnet", fr: "Récents", tr: "Son kullanılanlar", tw: "最近開啟", ko: "최근 항목", uk: "Нещодавні", pl: "Ostatnie"))
            } else {
                hint
            }
        },
        DT_SINGLELINE | DT_VCENTER,
    );

    if let Some((l, t, hot, len)) = v.menu {
        let (mw, pad, ih) = (p(MENU_W), p(MENU_PAD), p(MENU_ITEM_H));
        let mh = pad * 2 + len as i32 * ih;
        let mut g: *mut GpGraphics = null_mut();
        GdipCreateFromHDC(dc, &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        round_rect(g, l as f32, t as f32, mw as f32, mh as f32, 10.0 * s, c_border());
        round_rect(g, (l + 1) as f32, (t + 1) as f32, (mw - 2) as f32, (mh - 2) as f32, 9.0 * s, c_menu_bg());
        round_rect(g, (l + pad) as f32, (t + pad + hot as i32 * ih) as f32, (mw - 2 * pad) as f32, ih as f32, 7.0 * s, c_menu_hot());
        GdipDeleteGraphics(g);
        for (i, &item) in v.menu_items.iter().enumerate().take(len) {
            let label = menu_labels()[item];
            let label = if item == 4 && v.menu_pinned {
                winrust_common::t!("Убрать из Пуска", "Remove from Start", ar: "الإزالة من ابدأ", ja: "スタートから削除", pt: "Remover do Iniciar", zh: "从开始菜单移除", es: "Quitar de Inicio", de: "Aus Start entfernen", fr: "Retirer de Démarrer", tr: "Başlat'tan kaldır", tw: "從開始功能表移除", uk: "Прибрати з Пуску", pl: "Usuń z menu Start")
            } else if item == 5 && v.menu_search_pinned {
                winrust_common::t!("Открепить в поиске", "Unpin from search", ar: "إلغاء التثبيت من البحث", ja: "検索のピン留めを外す", pt: "Desafixar da busca", zh: "取消搜索置顶", es: "Dejar de fijar en la búsqueda", de: "In der Suche lösen", fr: "Désépingler de la recherche", tr: "Aramadaki sabitlemeyi kaldır", tw: "取消搜尋置頂", ko: "검색 고정 해제", uk: "Відкріпити з пошуку", pl: "Odepnij od wyszukiwania")
            } else {
                label
            };
            let y0 = t + pad + i as i32 * ih;
            let c = if !v.run && item == menu_labels().len() - 1 { DANGER } else { c_text() };
            text(dc, v.fonts[F_PATH], c, RECT { left: l + pad + p(12), top: y0, right: l + mw - pad, bottom: y0 + ih }, label, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        }
    }
}

