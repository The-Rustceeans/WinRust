use super::*;
use i18n::style as st;
use std::{fs, io::{self, Read, Write}, path::Path};

// Version 1: bar size, icon percentage, opacity, edge and auto-hide.
// The last two are indexes in the settings UI order, not enum discriminants.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Snapshot([u8; 5]);

fn seal(body: &str) -> String {
    format!("{body}\n{}\n", i18n::store::sha256_hex(body.as_bytes()))
}

impl Snapshot {
    fn current() -> Self {
        let side = st::SIDES.iter().position(|s| *s == st::side()).unwrap_or_default();
        let hide = st::AUTOHIDES.iter().position(|s| *s == st::autohide_mode()).unwrap_or_default();
        Self([st::bar_size(), st::icon_size(), st::bar_opacity(), side as u8, hide as u8])
    }

    fn encode(self) -> String {
        let [size, icon, opacity, edge, hide] = self.0;
        seal(&format!("WR1 {size} {icon} {opacity} {edge} {hide}"))
    }

    fn merge(mut self, other: Self, scope: usize) -> Self {
        if scope != 2 { self.0[..3].copy_from_slice(&other.0[..3]); }
        if scope != 1 { self.0[3..].copy_from_slice(&other.0[3..]); }
        self
    }
}

fn decode(text: &str) -> io::Result<Snapshot> {
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    let mut parts = text.split_ascii_whitespace();
    if parts.next() != Some("WR1") { return Err(bad()); }
    let mut values = [0; 5];
    for v in &mut values { *v = parts.next().and_then(|p| p.parse().ok()).ok_or_else(bad)?; }
    let [size, icon, opacity, edge, hide] = values;
    if !st::BAR_SIZES.contains(&size) || !st::ICON_SIZES.contains(&icon) || opacity > 100
        || edge as usize >= st::SIDES.len() || hide as usize >= st::AUTOHIDES.len()
        || Snapshot(values).encode() != text { return Err(bad()); }
    Ok(Snapshot(values))
}

fn read(path: &Path) -> io::Result<Snapshot> {
    let mut text = String::new();
    fs::File::open(path)?.take(256).read_to_string(&mut text)?;
    decode(&text)
}

fn write(path: &Path, snapshot: Snapshot) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(snapshot.encode().as_bytes())?;
    file.sync_all()?;
    drop(file);
    if read(path)? != snapshot { return Err(io::ErrorKind::InvalidData.into()); }
    Ok(())
}

fn apply(old: Snapshot, new: Snapshot, mut set: impl FnMut(usize, u8) -> io::Result<()>) -> io::Result<()> {
    for (i, value) in new.0.into_iter().enumerate() {
        if old.0[i] == value { continue; }
        if let Err(err) = set(i, value) {
            let mut rollback = Ok(());
            for j in (0..i).rev() {
                if old.0[j] != new.0[j] { rollback = rollback.and(set(j, old.0[j])); }
            }
            rollback?;
            return Err(err);
        }
    }
    Ok(())
}

fn folder() -> io::Result<PathBuf> {
    let root = std::env::var_os("APPDATA").ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(root).join("WinRust").join("Bar backups"))
}

fn restore(path: &Path, scope: usize) -> io::Result<PathBuf> {
    let old = Snapshot::current();
    let new = old.merge(read(path)?, scope);
    if bar_settings_locked() || (old.0[2] != new.0[2] && st::following_windows()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let dir = folder()?;
    fs::create_dir_all(&dir)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let backup = dir.join(format!("before-{stamp}.wrbar"));
    write(&backup, old)?;
    apply(old, new, |i, v| match i {
        0 => st::try_set_bar_size(v),
        1 => st::try_set_icon_size(v),
        2 => st::try_set_bar_opacity(v),
        3 => st::try_set_side(st::SIDES[v as usize]),
        _ => st::try_set_autohide_mode(st::AUTOHIDES[v as usize]),
    })?;
    Ok(backup)
}

thread_local! { static SCOPE: Cell<usize> = const { Cell::new(0) }; }

fn label() -> &'static str {
    t!("Резервная копия панели", "Bar backup", ar: "النسخة الاحتياطية للشريط", tw: "工作列備份", zh: "任务栏备份", ja: "バーのバックアップ", ko: "작업 표시줄 백업", de: "Leistensicherung", fr: "Sauvegarde de la barre", es: "Copia de la barra", pt: "Cópia da barra", cs: "Záloha panelu", tr: "Çubuk yedeği", uk: "Резервна копія панелі", it: "Backup della barra")
}

unsafe fn transfer(export: bool) {
    let Some(file) = pick_file(WIN.get(), export, "WinRust (*.wrbar)\0*.wrbar\0", "wrbar", "WinRust.wrbar") else { return };
    let path = Path::new(&file);
    let result = if export {
        write(path, Snapshot::current()).map(|_| path.to_owned())
    } else {
        if MessageBoxW(WIN.get(), wide(t!("Сохранить текущие параметры и восстановить выбранные?", "Back up current settings and restore the selection?", ar: "نسخ الإعدادات الحالية احتياطيًا واستعادة التحديد؟", tw: "先備份目前設定，再還原所選項目？", zh: "先备份当前设置，再还原所选项目？", ja: "現在の設定を保存して選択項目を復元しますか？", ko: "현재 설정을 백업하고 선택 항목을 복원할까요?", de: "Aktuelle Einstellungen sichern und Auswahl wiederherstellen?", fr: "Sauvegarder les réglages et restaurer la sélection ?", es: "¿Guardar los ajustes y restaurar la selección?", pt: "Salvar as configurações e restaurar a seleção?", cs: "Zálohovat nastavení a obnovit výběr?", tr: "Ayarlar yedeklenip seçim geri yüklensin mi?", uk: "Зберегти налаштування й відновити вибране?", it: "Fare il backup delle impostazioni attuali e ripristinare la selezione?")).as_ptr(), wide(label()).as_ptr(), MB_YESNO | MB_DEFBUTTON2) != IDYES { return; }
        let result = restore(path, SCOPE.get());
        relook(true);
        second::invalidate();
        result
    };
    let (msg, icon) = match result {
        Ok(p) => (format!("{}\n{}", t!("Копия сохранена", "Backup saved", ar: "حُفظت النسخة الاحتياطية", tw: "已儲存備份", zh: "已保存备份", ja: "バックアップを保存しました", ko: "백업 저장됨", de: "Sicherung gespeichert", fr: "Sauvegarde créée", es: "Copia guardada", pt: "Cópia salva", cs: "Záloha uložena", tr: "Yedek kaydedildi", uk: "Копію збережено", it: "Backup salvato"), p.display()), MB_ICONINFORMATION),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => (t!("Повреждённый или неподдерживаемый файл", "Damaged or unsupported backup", ar: "نسخة احتياطية تالفة أو غير مدعومة", tw: "備份檔已損毀或版本不支援", zh: "备份文件已损坏或版本不支持", ja: "破損または未対応のバックアップ", ko: "손상되었거나 지원되지 않는 백업", de: "Sicherung beschädigt oder nicht unterstützt", fr: "Sauvegarde endommagée ou non prise en charge", es: "Copia dañada o incompatible", pt: "Cópia danificada ou incompatível", cs: "Poškozená nebo nepodporovaná záloha", tr: "Bozuk veya desteklenmeyen yedek", uk: "Пошкоджена або непідтримувана копія", it: "Backup danneggiato o non supportato").into(), MB_ICONERROR),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (t!("Выберите новое имя", "Choose a new filename", ar: "اختيار اسم ملف جديد", tw: "請使用新的檔名", zh: "请使用新文件名", ja: "別のファイル名を指定してください", ko: "새 파일 이름을 선택하세요", de: "Neuen Dateinamen wählen", fr: "Choisissez un nouveau nom", es: "Elige otro nombre", pt: "Escolha outro nome", cs: "Zvolte nový název", tr: "Yeni bir ad seçin", uk: "Виберіть нове ім’я", it: "Scegli un nuovo nome file").into(), MB_ICONERROR),
        Err(e) => (format!("{}\n{e}", t!("Ошибка", "Operation failed", ar: "فشلت العملية", tw: "操作失敗", zh: "操作失败", ja: "操作失敗", ko: "작업 실패", de: "Vorgang fehlgeschlagen", fr: "Échec", es: "Error", pt: "Falha", cs: "Operace selhala", tr: "İşlem başarısız", uk: "Помилка", it: "Operazione non riuscita")), MB_ICONERROR),
    };
    MessageBoxW(WIN.get(), wide(&msg).as_ptr(), wide(label()).as_ptr(), icon);
}

pub(super) fn rows() -> [Row; 5] {
    let all = t!("Все", "All", ar: "الكل", tw: "全部", zh: "全部", ja: "すべて", ko: "전체", de: "Alle", fr: "Tout", es: "Todo", pt: "Tudo", cs: "Vše", tr: "Tümü", uk: "Усе", it: "Tutte");
    let look = t!("Вид", "Appearance", ar: "المظهر", tw: "外觀", zh: "外观", ja: "外観", ko: "모양", de: "Aussehen", fr: "Aspect", es: "Aspecto", pt: "Aparência", cs: "Vzhled", tr: "Görünüm", uk: "Вигляд", it: "Aspetto");
    let layout = t!("Положение", "Placement", ar: "الموضع", tw: "位置", zh: "位置", ja: "位置", ko: "위치", de: "Position", fr: "Position", es: "Posición", pt: "Posição", cs: "Poloha", tr: "Konum", uk: "Положення", it: "Posizione");
    [
        head(label()),
        Row::new(t!("Размер панели и значков, непрозрачность · край экрана и автоскрытие", "Bar size, icon size and opacity · Screen edge and auto-hide", ar: "حجم الشريط وحجم الأيقونة والعتامة · حافة الشاشة والإخفاء التلقائي", tw: "外觀包含工作列大小、圖示大小與不透明度。位置包含螢幕邊緣與自動隱藏。", zh: "外观包含任务栏大小、图标大小和不透明度。位置包含屏幕边缘和自动隐藏。", ja: "バーとアイコンのサイズ、不透明度・位置と自動非表示", ko: "표시줄 및 아이콘 크기와 불투명도 · 위치와 자동 숨김", de: "Leisten- und Symbolgröße, Deckkraft · Rand und Ausblenden", fr: "Taille de la barre et des icônes, opacité · Bord et masquage auto", es: "Tamaño de barra e iconos, opacidad · Borde y ocultación automática", pt: "Tamanho da barra e ícones, opacidade · Borda e ocultação automática", cs: "Velikost panelu a ikon, krytí · Okraj a skrývání", tr: "Çubuk ve simge boyutu, opaklık · Kenar ve otomatik gizleme", uk: "Розмір панелі й піктограм, непрозорість · Край і приховування", it: "Dimensione della barra, dimensione delle icone e opacità · Bordo dello schermo e nascondimento automatico"), Kind::Note, |_| {}),
        Row::new(t!("Экспорт в новый файл", "Export to a new file", ar: "التصدير إلى ملف جديد", tw: "匯出至新檔案", zh: "导出到新文件", ja: "新しいファイルに書き出す", ko: "새 파일로 내보내기", de: "In neue Datei exportieren", fr: "Exporter vers un nouveau fichier", es: "Exportar a un archivo nuevo", pt: "Exportar para novo arquivo", cs: "Exportovat do nového souboru", tr: "Yeni dosyaya aktar", uk: "Експорт у новий файл", it: "Esporta in un nuovo file"), Kind::Action, |_| unsafe { transfer(true) }),
        choice(t!("Восстановить", "Restore scope", ar: "نطاق الاستعادة", tw: "還原範圍", zh: "还原范围", ja: "復元対象", ko: "복원 범위", de: "Auswahl", fr: "Sélection", es: "Restaurar", pt: "Restaurar", cs: "Rozsah", tr: "Kapsam", uk: "Обсяг", it: "Ambito del ripristino"), &[(0, all.into()), (1, look.into()), (2, layout.into())], SCOPE.get(), |i| SCOPE.set(i)),
        Row::new(t!("Восстановить из файла", "Restore from file", ar: "الاستعادة من ملف", tw: "從檔案還原", zh: "从文件还原", ja: "ファイルから復元", ko: "파일에서 복원", de: "Aus Datei wiederherstellen", fr: "Restaurer depuis un fichier", es: "Restaurar desde un archivo", pt: "Restaurar de arquivo", cs: "Obnovit ze souboru", tr: "Dosyadan geri yükle", uk: "Відновити з файлу", it: "Ripristina da file"), Kind::Action, |_| unsafe { transfer(false) }),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_corrupt_unknown_or_out_of_range_values() {
        let valid = Snapshot([1, 60, 85, 0, 1]);
        let text = valid.encode();
        assert_eq!(decode(&text).unwrap(), valid);
        assert!(decode(&text.replace("60", "70")).is_err());
        for bad in ["WR2 1 60 85 0 1", "WR1 1 61 85 0 1", "WR1 1 60 85 0 1 ../a.exe", "WR1 1 60 85 4 1"] {
            assert!(decode(&seal(bad)).is_err());
        }
    }
    #[test]
    fn backup_is_verified_and_never_overwrites_an_existing_file() {
        let file = std::env::temp_dir().join(format!("wrbar-{}-{}.wrbar", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let old = Snapshot([3, 100, 0, 3, 2]);
        write(&file, old).unwrap();
        assert!(write(&file, Snapshot([1, 60, 85, 0, 1])).is_err());
        assert_eq!(read(&file).unwrap(), old);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn selective_restore_and_failure() {
        let old = Snapshot([1, 60, 85, 0, 1]);
        let new = Snapshot([2, 70, 100, 2, 2]);
        assert_eq!(old.merge(new, 1).0, [2, 70, 100, 0, 1]);
        assert_eq!(old.merge(new, 2).0, [1, 60, 85, 2, 2]);
        let mut live = old;
        apply(old, new, |i, value| { live.0[i] = value; Ok(()) }).unwrap();
        assert_eq!(live, new);
        live = old;
        let result = apply(old, new, |i, v| {
            if i == 3 && v == 2 { return Err(std::io::ErrorKind::PermissionDenied.into()); }
            live.0[i] = v;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(live, old);
    }
}
