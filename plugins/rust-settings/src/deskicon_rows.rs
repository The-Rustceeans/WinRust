//! Custom rows for the Appearance section of rust-settings: the five desktop icons controlled by Windows'
//! Personalization -> Themes -> "Desktop icon settings" dialog, plus a shortcut to that dialog. The page builder in
//! `rows/pages.rs` calls `append` after the Appearance toggles.

use super::*;
use winrust_common::deskicons;

/// Opens Windows Settings' Themes page; Windows' own "Desktop icon settings" link lives there too.
/// `security::open_uri` only lets Defender links through, so open the address directly (as `default_apps::open` does).
pub(super) unsafe fn open_theme_page(hwnd: HWND) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let (op, uri) = (wide("open"), wide("ms-settings:themes"));
    unsafe { ShellExecuteW(hwnd, op.as_ptr(), uri.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub(super) fn append(rows: &mut Vec<Row>) {
    rows.extend([
        Row::Header(t!("Значки рабочего стола", "Desktop icons", ja: "デスクトップ アイコン", pt: "Ícones da área de trabalho", zh: "桌面图标", es: "Iconos del escritorio", de: "Desktopsymbole", fr: "Icônes du bureau", tr: "Masaüstü simgeleri", tw: "桌面圖示", ko: "바탕 화면 아이콘", uk: "Значки робочого стола").into()),
        toggle_row(t!("Этот компьютер", "This PC", ja: "PC", pt: "Este Computador", zh: "此电脑", es: "Este equipo", de: "Dieser PC", fr: "Ce PC", tr: "Bu Bilgisayar", tw: "本機", ko: "내 PC", uk: "Цей ПК"), deskicons::SETTINGS_KEY, deskicons::THIS_PC, 0, u32::from(deskicons::default_hidden(deskicons::THIS_PC))),
        toggle_row(t!("Корзина", "Recycle Bin", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera de reciclaje", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик"), deskicons::SETTINGS_KEY, deskicons::RECYCLE_BIN, 0, u32::from(deskicons::default_hidden(deskicons::RECYCLE_BIN))),
        toggle_row(t!("Папка пользователя", "User's files", ja: "ユーザーのフォルダー", pt: "Arquivos do usuário", zh: "用户的文件", es: "Archivos del usuario", de: "Ordner des Benutzers", fr: "Dossiers de l’utilisateur", tr: "Kullanıcının klasörü", tw: "使用者的資料夾", ko: "사용자 폴더", uk: "Файли користувача"), deskicons::SETTINGS_KEY, deskicons::USERS_FILES, 0, u32::from(deskicons::default_hidden(deskicons::USERS_FILES))),
        toggle_row(t!("Панель управления", "Control Panel", ja: "コントロール パネル", pt: "Painel de Controle", zh: "控制面板", es: "Panel de control", de: "Systemsteuerung", fr: "Panneau de configuration", tr: "Denetim Masası", tw: "控制台", ko: "제어판", uk: "Панель керування"), deskicons::SETTINGS_KEY, deskicons::CONTROL_PANEL, 0, u32::from(deskicons::default_hidden(deskicons::CONTROL_PANEL))),
        toggle_row(t!("Сеть", "Network", ja: "ネットワーク", pt: "Rede", zh: "网络", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", ko: "네트워크", uk: "Мережа"), deskicons::SETTINGS_KEY, deskicons::NETWORK, 0, u32::from(deskicons::default_hidden(deskicons::NETWORK))),
        Row::Item(t!("Параметры темы Windows…", "Windows theme settings…", ja: "Windows のテーマの設定…", pt: "Configurações de tema do Windows…", zh: "Windows 主题设置…", es: "Configuración de temas de Windows…", de: "Windows-Designeinstellungen …", fr: "Paramètres des thèmes Windows…", tr: "Windows tema ayarları…", tw: "Windows 佈景主題設定…", ko: "Windows 테마 설정…", uk: "Параметри теми Windows…").into(), String::new(), Cmd::ThemesPage),
    ]);
}
