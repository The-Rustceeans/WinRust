//! Devices grouped by class (absent ones too on request), problem codes, enable/disable, rescan, and Windows' own
//! driver update, rollback and removal, also in a right-click menu per device. Changes need administrator.
use crate::gui::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use winrust_common::{t, tf};

mod driver;
mod guard;
mod menu;

use guard::{Guard, PROTECTED, removal};

#[derive(Clone)]
struct Dev {
    data: SP_DEVINFO_DATA,
    name: String,
    class: String,
    maker: String,
    hwid: String,
    problem: u32,
    absent: bool,
}

thread_local! {
    static DEVS: RefCell<Vec<Dev>> = const { RefCell::new(Vec::new()) };
    static SET: Cell<HDEVINFO> = const { Cell::new(0 as HDEVINFO) };
    static CTL: Cell<[isize; 2]> = const { Cell::new([0; 2]) }; // tree, info
    static HIDDEN: Cell<bool> = const { Cell::new(false) };
    static CLASSES: RefCell<Vec<(HTREEITEM, String)>> = const { RefCell::new(Vec::new()) }; // the top rows of the tree
}

fn ctl_h(i: usize) -> HWND {
    CTL.get()[i] as HWND
}

fn property(set: HDEVINFO, d: &SP_DEVINFO_DATA, what: u32) -> String {
    let mut b = [0u16; 512];
    let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(set, d, what, null_mut(), b.as_mut_ptr().cast(), 1022, null_mut()) } != 0;
    if ok { from_w(&b) } else { String::new() } // a multi-string gives its first line
}

fn load() {
    if SET.get() != 0 as HDEVINFO {
        unsafe { SetupDiDestroyDeviceInfoList(SET.get()) };
    }
    let present = if HIDDEN.get() { 0 } else { DIGCF_PRESENT };
    let set = unsafe { SetupDiGetClassDevsW(null(), null(), null_mut(), DIGCF_ALLCLASSES | present) };
    SET.set(set);
    let mut root = 0; unsafe { CM_Locate_DevNodeW(&mut root, null(), CM_LOCATE_DEVNODE_NORMAL) };
    let mut devs = vec![];
    for i in 0.. {
        let mut d: SP_DEVINFO_DATA = unsafe { std::mem::zeroed() };
        d.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
        if unsafe { SetupDiEnumDeviceInfo(set, i, &mut d) } == 0 {
            break;
        }
        if d.DevInst == root {
            continue; } // what all the others hang from: nameless, Windows leaves it out too
        let mut name = property(set, &d, SPDRP_FRIENDLYNAME);
        if name.is_empty() {
            name = property(set, &d, SPDRP_DEVICEDESC);
        }
        if name.is_empty() {
            name = t!("Неизвестное устройство", "Unknown device", ar: "جهاز غير معروف", ja: "不明なデバイス", pt: "Dispositivo desconhecido", zh: "未知设备", es: "Dispositivo desconocido", de: "Unbekanntes Gerät", fr: "Périphérique inconnu", tr: "Bilinmeyen aygıt", tw: "未知的裝置", ko: "알 수 없는 장치", uk: "Невідомий пристрій", it: "Dispositivo sconosciuto").into();
        }
        let (mut status, mut problem) = (0, 0);
        // no status at all = the device is not there now
        let absent = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, d.DevInst, 0) } != 0;
        if absent || status & DN_HAS_PROBLEM == 0 {
            problem = 0;
        }
        devs.push(Dev { data: d, name, class: property(set, &d, SPDRP_CLASS), maker: property(set, &d, SPDRP_MFG), hwid: property(set, &d, SPDRP_HARDWAREID), problem, absent });
    }
    let tree = ctl_h(0);
    // the classes that are open and the device that is selected stay so in the new list
    let open: Vec<String> = CLASSES.take().into_iter().filter(|c| send(tree, TVM_GETITEMSTATE, c.0 as usize, TVIS_EXPANDED as isize) as u32 & TVIS_EXPANDED != 0).map(|c| c.1).collect();
    let was = selected_dev().map(|d| d.data.DevInst);
    let mut again = 0;
    send(tree, TVM_DELETEITEM, 0, TVI_ROOT);
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, d) in devs.iter().enumerate() {
        let mut b = [0u16; 256];
        let ok = unsafe { SetupDiGetClassDescriptionW(&d.data.ClassGuid, b.as_mut_ptr(), 256, null_mut()) } != 0;
        groups.entry(if ok { from_w(&b) } else { t!("Другие устройства", "Other devices", ar: "أجهزة أخرى", tw: "其他裝置", uk: "Інші пристрої", es: "Otros dispositivos", fr: "Autres périphériques", de: "Andere Geräte", tr: "Diğer aygıtlar", it: "Altri dispositivi").into() }).or_default().push(i);
    }
    DEVS.set(devs.clone());
    for (class, mut ids) in groups {
        ids.sort_by_key(|&i| devs[i].name.to_lowercase());
        let top = node(tree, 0, &class, -1, true);
        let mut unfold = open.contains(&class);
        CLASSES.with_borrow_mut(|c| c.push((top, class)));
        for i in ids {
            let d = &devs[i];
            unfold |= d.problem != 0;
            let label = match (d.absent, d.problem) {
                (true, _) => format!("{} ({})", d.name, t!("отсутствует", "not connected", ar: "غير متصل", tw: "未連線", uk: "відсутнє", es: "no conectado", fr: "non connecté", de: "nicht angeschlossen", tr: "bağlı değil", it: "non connesso")),
                (false, 0) => d.name.clone(),
                _ => format!("⚠ {}", d.name),
            };
            let item = node(tree, top, &label, i as isize, false);
            if was == Some(d.data.DevInst) {
                again = item;
            }
        }
        if unfold {
            expand(tree, top);
        }
    }
    set_text(ctl_h(1), "");
    if again != 0 {
        send(tree, TVM_SELECTITEM, TVGN_CARET as usize, again); // shows its details too
    }
}

fn selected_dev() -> Option<Dev> {
    let item = tree_next(ctl_h(0), TVGN_CARET, 0);
    let i = tree_param(ctl_h(0), item).filter(|&i| i >= 0)? as usize;
    DEVS.with_borrow(|v| v.get(i).cloned())
}

fn problem_text(code: u32) -> String {
    match code {
        0 => t!("Работает нормально", "Working properly", ar: "يعمل بشكل صحيح", tw: "運作正常", uk: "Працює нормально", es: "Funciona correctamente", fr: "Fonctionne correctement", de: "Funktioniert einwandfrei", tr: "Düzgün çalışıyor", it: "Funziona correttamente").into(),
        22 => t!("Отключено (код 22)", "Disabled (code 22)", ar: "معطّل (الرمز 22)", tw: "已停用 (代碼 22)", uk: "Вимкнено (код 22)", es: "Deshabilitado (código 22)", fr: "Désactivé (code 22)", de: "Deaktiviert (Code 22)", tr: "Devre dışı (kod 22)", it: "Disabilitato (codice 22)").into(),
        28 => t!("Нет драйвера (код 28)", "No driver (code 28)", ar: "لا يوجد برنامج تشغيل (الرمز 28)", tw: "沒有驅動程式 (代碼 28)", uk: "Немає драйвера (код 28)", es: "Sin controlador (código 28)", fr: "Aucun pilote (code 28)", de: "Kein Treiber (Code 28)", tr: "Sürücü yok (kod 28)", it: "Nessun driver (codice 28)").into(),
        c => tf!("Ошибка, код {c}", "Problem, code {c}", ar: "مشكلة، الرمز {c}", tw: "發生問題，代碼 {c}", uk: "Помилка, код {c}", es: "Problema, código {c}", fr: "Problème, code {c}", de: "Problem, Code {c}", tr: "Sorun, kod {c}", it: "Problema, codice {c}"),
    }
}

fn describe() {
    let s = selected_dev().map_or(String::new(), |d| {
        let status = if d.absent { t!("Не подключено", "Not connected", ar: "غير متصل", tw: "未連線", uk: "Не підключено", es: "No conectado", fr: "Non connecté", de: "Nicht angeschlossen", tr: "Bağlı değil", it: "Non connesso").into() } else { problem_text(d.problem) };
        let driver = driver::line(&d.data);
        let driver = if driver.is_empty() { driver } else { format!("{}: {driver}\r\n", t!("Драйвер", "Driver", ar: "برنامج التشغيل", ja: "ドライバー", pt: "Driver", zh: "驱动程序", es: "Controlador", de: "Treiber", fr: "Pilote", tr: "Sürücü", tw: "驅動程式", uk: "Драйвер", it: "Driver")) };
        format!("{}\r\n\r\n{}: {}\r\n{}: {}\r\n{}: {}\r\n{driver}ID: {}", d.name, t!("Состояние", "Status", ar: "الحالة", tw: "狀態", uk: "Стан", es: "Estado", fr: "État", de: "Status", tr: "Durum", it: "Stato"), status, t!("Изготовитель", "Manufacturer", ar: "الشركة المصنّعة", tw: "製造商", uk: "Виробник", es: "Fabricante", fr: "Fabricant", de: "Hersteller", tr: "Üretici", it: "Produttore"), d.maker, t!("Класс", "Class", ar: "الفئة", tw: "類別", uk: "Клас", es: "Clase", fr: "Classe", de: "Klasse", tr: "Sınıf", it: "Classe"), d.class, d.hwid)
    });
    set_text(ctl_h(1), &s);
}

fn change(h: HWND, enable: bool) {
    let Some(d) = selected_dev() else { return };
    if !enable {
        if PROTECTED.contains(&d.class.to_lowercase().as_str()) {
            return info(h, t!("Это устройство нужно самой системе, отключать его здесь нельзя", "Windows needs this device; it cannot be disabled here", ar: "يحتاج Windows إلى هذا الجهاز؛ لا يمكن تعطيله هنا", tw: "Windows 需要此裝置，無法在此停用", uk: "Цей пристрій потрібен самій системі, вимикати його тут не можна", es: "Windows necesita este dispositivo; no se puede deshabilitar aquí", fr: "Windows a besoin de ce périphérique ; il ne peut pas être désactivé ici", de: "Windows braucht dieses Gerät; es kann hier nicht deaktiviert werden", tr: "Windows'un bu aygıta ihtiyacı var; burada devre dışı bırakılamaz", it: "Windows ha bisogno di questo dispositivo; non può essere disabilitato da qui"));
        }
        if !confirm(h, &tf!("Отключить «{}»?", "Disable '{}'?", ar: "تعطيل '{}'؟", tw: "要停用「{}」嗎？", uk: "Вимкнути «{}»?", es: "¿Deshabilitar «{}»?", fr: "Désactiver « {} » ?", de: "„{}“ deaktivieren?", tr: "\"{}\" devre dışı bırakılsın mı?", it: "Disabilitare '{}'?", d.name)) {
            return;
        }
    }
    let mut p: SP_PROPCHANGE_PARAMS = unsafe { std::mem::zeroed() };
    p.ClassInstallHeader = SP_CLASSINSTALL_HEADER { cbSize: size_of::<SP_CLASSINSTALL_HEADER>() as u32, InstallFunction: DIF_PROPERTYCHANGE };
    p.StateChange = if enable { DICS_ENABLE } else { DICS_DISABLE };
    p.Scope = DICS_FLAG_GLOBAL;
    let ok = unsafe {
        SetupDiSetClassInstallParamsW(SET.get(), &d.data, &p.ClassInstallHeader, size_of::<SP_PROPCHANGE_PARAMS>() as u32) != 0 && SetupDiCallClassInstaller(DIF_PROPERTYCHANGE, SET.get(), &d.data) != 0
    };
    if ok {
        load();
    } else {
        let code = std::io::Error::last_os_error();
        info(h, &format!("{code}\n\n{}", t!("Нужны права администратора: меню «Действие».", "Administrator rights are needed: see the Action menu.", tw: "需要系統管理員權限：請見「動作」選單。", uk: "Потрібні права адміністратора: меню «Дія».", ar: "حقوق المسؤول مطلوبة: راجع قائمة الإجراء.", es: "Se necesitan derechos de administrador: consulte el menú Acción.", fr: "Il faut les droits d’administrateur : voir le menu Action.", de: "Administratorrechte sind erforderlich: siehe Menü „Aktion“.", tr: "Yönetici hakları gerekiyor: Eylem menüsüne bakın.", it: "Servono i diritti di amministratore: vedi il menu Azione.")));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Driver {
    Update,
    Rollback,
    Uninstall,
}

/// Windows' own driver calls (newdev.dll), so its wizard, checks and restore points apply.
fn driver(h: HWND, what: Driver) {
    let Some(d) = selected_dev() else { return };
    let guard = if what == Driver::Uninstall { removal(&d.class, d.absent) } else { Guard::Free };
    if guard == Guard::Refuse {
        return info(h, t!("Это устройство нужно самой системе, удалять его здесь нельзя", "Windows needs this device; it cannot be removed here", ar: "يحتاج Windows إلى هذا الجهاز؛ لا يمكن إزالته هنا", tw: "Windows 需要此裝置，無法在此移除", uk: "Цей пристрій потрібен самій системі, видаляти його тут не можна", es: "Windows necesita este dispositivo; no se puede quitar aquí", fr: "Windows a besoin de ce périphérique ; il ne peut pas être supprimé ici", de: "Windows braucht dieses Gerät; es kann hier nicht entfernt werden", tr: "Windows'un bu aygıta ihtiyacı var; buradan kaldırılamaz", it: "Windows ha bisogno di questo dispositivo; non può essere rimosso da qui"));
    }
    let ask = match what {
        Driver::Update => None,
        Driver::Rollback => Some(tf!("Откатить драйвер «{}» к предыдущему?", "Roll '{}' back to its previous driver?", ar: "استرجاع '{}' إلى برنامج تشغيله السابق؟", tw: "要將「{}」回復至先前的驅動程式嗎？", uk: "Відкотити драйвер «{}» до попередньої версії?", es: "¿Volver «{}» a su controlador anterior?", fr: "Restaurer le pilote précédent de « {} » ?", de: "Den vorherigen Treiber von „{}“ wiederherstellen?", tr: "\"{}\" önceki sürücüsüne döndürülsün mü?", it: "Ripristinare il driver precedente di '{}'?", d.name)),
        Driver::Uninstall => Some(tf!("Удалить устройство «{}»?", "Remove the device '{}'?", ar: "إزالة الجهاز '{}'؟", tw: "要移除裝置「{}」嗎？", uk: "Видалити пристрій «{}»?", es: "¿Quitar el dispositivo «{}»?", fr: "Supprimer le périphérique « {} » ?", de: "Das Gerät „{}“ entfernen?", tr: "\"{}\" aygıtı kaldırılsın mı?", it: "Rimuovere il dispositivo '{}'?", d.name)),
    };
    if ask.is_some_and(|q| !confirm(h, &q)) {
        return;
    }
    if guard == Guard::Warn && !confirm(h, &tf!("«{}» — видеокарта. Экран может погаснуть или перейти в низкое разрешение и остаться таким до перезагрузки. Драйвер остаётся в Windows, поэтому после перезагрузки видеокарта вернётся.\n\nСохраните свою работу. Всё равно удалить?", "'{}' is a graphics card. The screen may go black or drop to a low resolution and stay so until a restart. Windows keeps the driver, so the card is back after a restart.\n\nSave your work first. Remove it anyway?", ar: "'{}' بطاقة رسومات. قد تصبح الشاشة سوداء أو تنخفض إلى دقة منخفضة وتبقى كذلك حتى إعادة التشغيل. يحتفظ Windows ببرنامج التشغيل، لذا تعود البطاقة بعد إعادة التشغيل.\n\nاحفظ عملك أولًا. إزالتها على أي حال؟", ja: "「{}」はグラフィックス カードです。画面が真っ暗になるか低い解像度になり、再起動するまでそのままになることがあります。ドライバーは Windows に残るため、再起動するとカードは元に戻ります。\n\n先に作業を保存してください。それでも削除しますか？", pt: "'{}' é uma placa de vídeo. A tela pode ficar preta ou cair para uma resolução baixa e continuar assim até reiniciar. O Windows mantém o driver, então a placa volta após reiniciar.\n\nSalve seu trabalho antes. Remover mesmo assim?", zh: "“{}”是显卡。屏幕可能会变黑或降到低分辨率，直到重新启动。Windows 会保留驱动程序，因此重新启动后显卡会恢复。\n\n请先保存您的工作。仍要卸载吗？", es: "«{}» es una tarjeta gráfica. La pantalla puede quedarse en negro o bajar a una resolución baja hasta reiniciar. Windows conserva el controlador, así que la tarjeta vuelve tras reiniciar.\n\nGuarde antes su trabajo. ¿Quitarla de todos modos?", de: "„{}“ ist eine Grafikkarte. Der Bildschirm kann schwarz werden oder auf eine niedrige Auflösung wechseln und bis zum Neustart so bleiben. Windows behält den Treiber, nach einem Neustart ist die Karte wieder da.\n\nSpeichern Sie zuerst Ihre Arbeit. Trotzdem entfernen?", fr: "« {} » est une carte graphique. L'écran peut devenir noir ou passer en basse résolution et le rester jusqu'au redémarrage. Windows conserve le pilote : la carte revient après un redémarrage.\n\nEnregistrez d'abord votre travail. La supprimer quand même ?", tr: "'{}' bir ekran kartı. Ekran kararabilir veya düşük çözünürlüğe geçebilir ve yeniden başlatana kadar öyle kalabilir. Windows sürücüyü saklar, bu yüzden kart yeniden başlatınca geri gelir.\n\nÖnce çalışmanızı kaydedin. Yine de kaldırılsın mı?", tw: "「{}」是顯示卡。螢幕可能會變黑或降為低解析度，直到重新啟動為止。Windows 會保留驅動程式，因此重新啟動後顯示卡會恢復。\n\n請先儲存您的工作。仍要移除嗎？", ko: "'{}'은(는) 그래픽 카드입니다. 화면이 검게 변하거나 낮은 해상도로 바뀌어 다시 시작할 때까지 그대로일 수 있습니다. Windows가 드라이버를 보관하므로 다시 시작하면 카드가 돌아옵니다.\n\n먼저 작업을 저장하세요. 그래도 제거할까요?", uk: "«{}» — відеокарта. Екран може згаснути або перейти в низьку роздільну здатність і залишитися таким до перезавантаження. Драйвер залишається у Windows, тому після перезавантаження відеокарта повернеться.\n\nСпершу збережіть свою роботу. Усе одно видалити?", it: "'{}' è una scheda grafica. Lo schermo potrebbe diventare nero o passare a una risoluzione bassa e restare così fino al riavvio. Windows conserva il driver, quindi la scheda torna dopo un riavvio.\n\nSalva prima il tuo lavoro. Rimuoverla comunque?", d.name)) {
        return;
    }
    let mut reboot = 0;
    let ok = unsafe {
        match what {
            Driver::Update => DiShowUpdateDevice(h, SET.get(), &d.data, 0, &mut reboot),
            Driver::Rollback => DiRollbackDriver(SET.get(), &d.data, h, 0, &mut reboot),
            Driver::Uninstall => DiUninstallDevice(h, SET.get(), &d.data, 0, &mut reboot),
        }
    } != 0;
    if !ok {
        let code = std::io::Error::last_os_error();
        // the wizard reports "cancelled" when it is just closed
        if code.raw_os_error() != Some(ERROR_CANCELLED as i32) {
            info(h, &format!("{code}\n\n{}", t!("Нужны права администратора: меню «Действие».", "Administrator rights are needed: see the Action menu.", tw: "需要系統管理員權限：請見「動作」選單。", uk: "Потрібні права адміністратора: меню «Дія».", ar: "حقوق المسؤول مطلوبة: راجع قائمة الإجراء.", es: "Se necesitan derechos de administrador: consulte el menú Acción.", fr: "Il faut les droits d’administrateur : voir le menu Action.", de: "Administratorrechte sind erforderlich: siehe Menü „Aktion“.", tr: "Yönetici hakları gerekiyor: Eylem menüsüne bakın.", it: "Servono i diritti di amministratore: vedi il menu Azione.")));
        }
        return;
    }
    if reboot != 0 {
        info(h, t!("Изменения вступят в силу после перезагрузки", "The change takes effect after a restart", ar: "يسري التغيير بعد إعادة التشغيل", tw: "變更將於重新啟動後生效", uk: "Зміни набудуть чинності після перезавантаження", es: "El cambio surte efecto tras reiniciar", fr: "Le changement prendra effet après un redémarrage", de: "Die Änderung wird nach einem Neustart wirksam", tr: "Değişiklik yeniden başlatınca geçerli olur", it: "La modifica ha effetto dopo un riavvio"));
    }
    load();
}

fn rescan() {
    let mut root = 0;
    unsafe {
        if CM_Locate_DevNodeW(&mut root, null(), 0) == 0 {
            CM_Reenumerate_DevNode(root, CM_REENUMERATE_SYNCHRONOUS);
        }
    }
    load();
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let tree = tree(h, 1);
            let info = ctl(h, "EDIT", "", (ES_MULTILINE | ES_READONLY) as u32, WS_EX_CLIENTEDGE, 2);
            CTL.set([tree as isize, info as isize]);
            menu(h, &[(t!("Действие", "Action", ar: "الإجراء", tw: "動作", uk: "Дія", es: "Acción", fr: "Action", de: "Aktion", tr: "Eylem", it: "Azione"), &[
                (1, t!("Включить", "Enable", ar: "تمكين", tw: "啟用", uk: "Увімкнути", es: "Habilitar", fr: "Activer", de: "Aktivieren", tr: "Etkinleştir", it: "Abilita")),
                (2, t!("Отключить…", "Disable…", ar: "تعطيل…", tw: "停用…", uk: "Вимкнути…", es: "Deshabilitar…", fr: "Désactiver…", de: "Deaktivieren…", tr: "Devre dışı bırak…", it: "Disabilita…")),
                (0, ""),
                (6, t!("Обновить драйвер…", "Update driver…", ar: "تحديث برنامج التشغيل…", tw: "更新驅動程式…", uk: "Оновити драйвер…", es: "Actualizar controlador…", fr: "Mettre à jour le pilote…", de: "Treiber aktualisieren…", tr: "Sürücüyü güncelleştir…", it: "Aggiorna driver…")),
                (7, t!("Откатить драйвер…", "Roll back driver…", ar: "استرجاع برنامج التشغيل…", tw: "回復驅動程式…", uk: "Відкотити драйвер…", es: "Volver al controlador anterior…", fr: "Restaurer le pilote précédent…", de: "Vorherigen Treiber wiederherstellen…", tr: "Sürücüyü geri al…", it: "Ripristina driver…")),
                (8, t!("Удалить устройство…", "Uninstall device…", ar: "إلغاء تثبيت الجهاز…", tw: "解除安裝裝置…", uk: "Видалити пристрій…", es: "Desinstalar dispositivo…", fr: "Désinstaller le périphérique…", de: "Gerät deinstallieren…", tr: "Aygıtı kaldır…", it: "Disinstalla dispositivo…")),
                (0, ""),
                (9, t!("Показать или скрыть отсутствующие", "Show or hide absent devices", ar: "إظهار الأجهزة الغائبة أو إخفاؤها", tw: "顯示或隱藏未連線的裝置", uk: "Показати або приховати відсутні", es: "Mostrar u ocultar dispositivos ausentes", fr: "Afficher ou masquer les périphériques absents", de: "Nicht angeschlossene Geräte ein- oder ausblenden", tr: "Bağlı olmayan aygıtları göster veya gizle", it: "Mostra o nascondi i dispositivi assenti")),
                (3, t!("Искать новое оборудование", "Scan for hardware changes", ar: "البحث عن تغييرات الأجهزة", tw: "掃描硬體變更", uk: "Шукати нове обладнання", es: "Buscar cambios de hardware", fr: "Rechercher les modifications du matériel", de: "Nach geänderter Hardware suchen", tr: "Donanım değişikliklerini tara", it: "Rileva modifiche hardware")),
                (4, t!("Обновить\tF5", "Refresh\tF5", ar: "تحديث\tF5", tw: "重新整理\tF5", uk: "Оновити\tF5", es: "Actualizar\tF5", fr: "Actualiser\tF5", de: "Aktualisieren\tF5", tr: "Yenile\tF5", it: "Aggiorna\tF5")),
                (5, t!("Перезапустить от администратора", "Restart as administrator", ar: "إعادة التشغيل كمسؤول", tw: "以系統管理員身分重新啟動", uk: "Перезапустити від адміністратора", es: "Reiniciar como administrador", fr: "Redémarrer en tant qu’administrateur", de: "Als Administrator neu starten", tr: "Yönetici olarak yeniden başlat", it: "Riavvia come amministratore")),
            ])]);
            load();
        }
        WM_SIZE => {
            let (cx, cy) = client(h);
            place(ctl_h(0), 0, 0, cx * 3 / 5, cy);
            place(ctl_h(1), cx * 3 / 5, 0, cx - cx * 3 / 5, cy);
        }
        WM_NOTIFY => {
            if notification(lp) == (1, TVN_SELCHANGEDW) {
                describe();
            }
        }
        WM_CONTEXTMENU if wp as isize == CTL.get()[0] => menu::open(h, lp),
        // menu and keys only: a control with the same id (the path field, the details box) sends WM_COMMAND too
        WM_COMMAND if lp == 0 => match wp & 0xffff {
            1 => change(h, true),
            2 => change(h, false),
            3 => rescan(),
            4 => load(),
            5 => elevate(h, "devices"),
            6 => driver(h, Driver::Update),
            7 => driver(h, Driver::Rollback),
            8 => driver(h, Driver::Uninstall),
            9 => {
                HIDDEN.set(!HIDDEN.get());
                load();
            }
            _ => {}
        },
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub fn run() {
    let h = window("wintools-devices", t!("Диспетчер устройств", "Device Manager", ar: "إدارة الأجهزة", tw: "裝置管理員", uk: "Диспетчер пристроїв", es: "Administrador de dispositivos", fr: "Gestionnaire de périphériques", de: "Geräte-Manager", tr: "Aygıt Yöneticisi", it: "Gestione dispositivi"), 860, 600, proc, MAIN, 0);
    keep_focus(h);
    crate::gui::run(h, &[(false, VK_F5, 4)]);
}

#[cfg(test)]
mod tests {
    use super::{Guard, removal};

    #[test]
    fn a_graphics_card_goes_after_a_warning_the_rest_of_the_system_stays() {
        assert_eq!(removal("Display", false), Guard::Warn);
        for class in ["USB", "System", "DiskDrive", "Keyboard", "Mouse", "HIDClass", "Processor"] {
            assert_eq!(removal(class, false), Guard::Refuse, "{class}");
            assert_eq!(removal(class, true), Guard::Free, "{class}");
        }
        assert_eq!(removal("Display", true), Guard::Free);
        assert_eq!(removal("Bluetooth", false), Guard::Free);
    }
}
