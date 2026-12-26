pub(crate) fn launcher_title() -> &'static str {
    winrust_common::t!("Поиск WinRust", "WinRust Search", ar: "بحث WinRust", zh: "WinRust 搜索", tw: "WinRust 搜尋", ja: "WinRust 検索", pt: "Pesquisa WinRust", cs: "Vyhledávání WinRust", es: "Búsqueda de WinRust", de: "WinRust-Suche", fr: "Recherche WinRust", tr: "WinRust Arama", ko: "WinRust 검색", uk: "Пошук WinRust", pl: "Wyszukiwanie WinRust")
}

pub(crate) fn size_text(b: u64) -> String {
    #[allow(clippy::match_overlapping_arm)] // first match wins
    let (v, u) = match b {
        0..1024 => return format!("{b} B"),
        ..1_048_576 => (b as f64 / 1024.0, "KB"),
        ..1_073_741_824 => (b as f64 / 1_048_576.0, "MB"),
        _ => (b as f64 / 1_073_741_824.0, "GB"),
    };
    format!("{v:.1} {u}")
}

/// "3 файла", "3 files", "3 ファイル", "3 arquivos", "3 个文件": Russian needs three forms, the others one.
pub(crate) fn count_text(n: usize, ru: (&str, &str, &str), en: &str, ja: &str, pt: &str, zh: &str) -> String {
    match winrust_common::lang!() {
        winrust_common::Lang::Ru => format!("{n} {}", match (n % 10, n % 100) {
            (1, x) if x != 11 => ru.0,
            (2..=4, x) if !(12..=14).contains(&x) => ru.1,
            _ => ru.2,
        }),
        winrust_common::Lang::Uk => {
            let forms = match en {
                "file" => ("файл", "файли", "файлів"),
                "item" => ("елемент", "елементи", "елементів"),
                "registry entry" => ("запис", "записи", "записів"),
                _ => ("результат", "результати", "результатів"),
            };
            format!("{n} {}", match (n % 10, n % 100) {
                (1, x) if x != 11 => forms.0,
                (2..=4, x) if !(12..=14).contains(&x) => forms.1,
                _ => forms.2,
            })
        }
        winrust_common::Lang::Pl => {
            let forms = match en {
                "file" => ("plik", "pliki", "plików"),
                "item" => ("element", "elementy", "elementów"),
                "registry entry" => ("wpis rejestru", "wpisy rejestru", "wpisów rejestru"),
                _ => ("wynik", "wyniki", "wyników"),
            };
            format!("{n} {}", match (n, n % 10, n % 100) {
                (1, _, _) => forms.0,
                (_, 2..=4, x) if !(12..=14).contains(&x) => forms.1,
                _ => forms.2,
            })
        }
        winrust_common::Lang::Es => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "archivo",
            ("file", false) => "archivos",
            ("item", true) => "elemento",
            ("item", false) => "elementos",
            ("registry entry", true) => "entrada del registro",
            ("registry entry", false) => "entradas del registro",
            (_, true) => "resultado",
            _ => "resultados",
        }),
        winrust_common::Lang::De => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "Datei",
            ("file", false) => "Dateien",
            ("item", true) => "Element",
            ("item", false) => "Elemente",
            ("registry entry", true) => "Registrierungseintrag",
            ("registry entry", false) => "Registrierungseinträge",
            (_, true) => "Ergebnis",
            _ => "Ergebnisse",
        }),
        winrust_common::Lang::Fr => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "fichier",
            ("file", false) => "fichiers",
            ("item", true) => "élément",
            ("item", false) => "éléments",
            ("registry entry", true) => "entrée du registre",
            ("registry entry", false) => "entrées du registre",
            (_, true) => "résultat",
            _ => "résultats",
        }),
        winrust_common::Lang::Tr => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "dosya",
            ("file", false) => "dosya",
            ("item", true) => "öğe",
            ("item", false) => "öğe",
            ("registry entry", true) => "kayıt defteri girdisi",
            ("registry entry", false) => "kayıt defteri girdisi",
            (_, true) => "sonuç",
            _ => "sonuç",
        }),
        winrust_common::Lang::ZhTw => format!("{n} {}", match (en, n == 1) {
            ("file", true) => "個檔案",
            ("file", false) => "個檔案",
            ("item", true) => "個項目",
            ("item", false) => "個項目",
            ("registry entry", true) => "個登錄檔項目",
            ("registry entry", false) => "個登錄檔項目",
            (_, true) => "筆結果",
            _ => "筆結果",
        }),
        winrust_common::Lang::Ko => format!("{n}{}", match en {
            "file" => "개 파일",
            "item" => "개 항목",
            "registry entry" => "개 레지스트리 항목",
            _ => "개 결과",
        }),
        winrust_common::Lang::Ja => format!("{n} {ja}"),
        winrust_common::Lang::Pt => format!("{n} {pt}"),
        winrust_common::Lang::Zh => format!("{n} {zh}"),
        winrust_common::Lang::Ar => {
            let forms = match en {
                "file" => ("ملف", "ملفان", "ملفات", "ملفًا"),
                "item" => ("عنصر", "عنصران", "عناصر", "عنصرًا"),
                "registry entry" => ("إدخال في السجل", "إدخالان في السجل", "إدخالات في السجل", "إدخالًا في السجل"),
                _ => ("نتيجة", "نتيجتان", "نتائج", "نتيجةً"),
            };
            format!("{n} {}", match (n, n % 100) { (1, _) => forms.0, (2, _) => forms.1, (_, 3..=10) => forms.2, (_, 11..=99) => forms.3, _ => forms.0 })
        }
        winrust_common::Lang::En | winrust_common::Lang::Cs => format!("{n} {en}{}", if n == 1 { "" } else { "s" }),
    }
}

pub(crate) fn files_text(n: usize) -> String {
    count_text(n, ("файл", "файла", "файлов"), "file", "ファイル", "arquivo", "个文件")
}

pub(crate) fn items_text(n: usize) -> String {
    count_text(n, ("элемент", "элемента", "элементов"), "item", "項目", "item", "个项目")
}

pub(crate) fn entries_text(n: usize) -> String {
    count_text(n, ("запись", "записи", "записей"), "registry entry", "エントリ", "entrada", "个注册表项")
}

pub(crate) fn results_text(n: usize) -> String {
    count_text(n, ("результат", "результата", "результатов"), "result", "件", "resultado", "个结果")
}


pub(crate) fn purge_working_hint(open: winrust_common::shortcuts::Shortcut, alt: winrust_common::shortcuts::Shortcut) -> String {
    let sc = if !open.is_none() { open } else { alt };
    if sc.is_none() {
        winrust_common::t!("Esc скроет карточку; результат появится при следующем открытии поиска.", "Esc hides this card; the result waits until you open search again.", ar: "يخفي Esc هذه البطاقة؛ وتنتظر النتيجة حتى تفتح البحث مجددًا.", ja: "Esc でこのカードを閉じます。結果は次回検索を開いたときに表示されます。", pt: "Esc oculta este cartão; o resultado aparece na próxima vez que abrir a pesquisa.", zh: "按 Esc 隐藏此卡片，结果会在下次打开搜索时显示。", es: "Esc oculta esta tarjeta; el resultado espera hasta la próxima vez que abras la búsqueda.", de: "Esc blendet diese Karte aus; das Ergebnis erscheint beim nächsten Öffnen der Suche.", fr: "Échap masque cette fenêtre\u{00A0}; le résultat s’affichera à la prochaine ouverture de la recherche.", tr: "Esc bu kartı gizler; sonuç aramayı bir sonraki açışında görünür.", tw: "按 Esc 隱藏此卡片；結果將在下次開啟搜尋時顯示。", uk: "Esc приховає картку; результат з'явиться під час наступного відкриття пошуку.", pl: "Esc ukrywa tę kartę; wynik czeka, aż ponownie otworzysz wyszukiwanie.").into()
    } else {
        winrust_common::tf!("Esc скроет карточку; результат появится при следующем {}.", "Esc hides this card; the result waits for the next {}.", ar: "يخفي Esc هذه البطاقة؛ وتنتظر النتيجة {} التالية.", ja: "Esc でこのカードを閉じます。結果は次回の {} で表示されます。", pt: "Esc oculta este cartão; o resultado aparece no próximo {}.", zh: "按 Esc 隐藏此卡片，结果会在下次 {} 时显示。", es: "Esc oculta esta tarjeta; el resultado espera al próximo {}.", de: "Esc blendet diese Karte aus; das Ergebnis wartet bis zum nächsten {}.", fr: "Échap masque cette fenêtre\u{00A0}; le résultat s’affichera au prochain {}.", tr: "Esc bu kartı gizler; sonucu sonraki {} açılışında görürsün.", tw: "按 Esc 隱藏此卡片；結果將在下次按下 {} 時顯示。", uk: "Esc приховає картку; результат з'явиться під час наступного {}.", pl: "Esc ukrywa tę kartę; wynik czeka na następne {}.", sc.format())
    }
}

