//! WinRust's file-only Open dialog. The caller keeps its original picker as a fallback.
#![allow(unsafe_op_in_unsafe_fn)]
mod listing;
mod paint;

use std::{cell::RefCell, path::{Path, PathBuf}, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*, Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{style::{pal, style, ui_face, icon_face}, t};

pub(crate) const READY: u32 = WM_APP+1;
pub(crate) const ACTION: u32 = WM_APP+2;
pub(crate) const UP: i32 = 1000;
pub(crate) const LOCATION: i32 = 1001;
pub(crate) const QUERY: i32 = 1002;
pub(crate) const LIST: i32 = 1003;
pub(crate) const NAME: i32 = 1004;
pub(crate) const TYPES: i32 = 1005;
pub(crate) const STATUS: i32 = 1006;
pub(crate) const NATIVE: i32 = 1007;
pub(crate) const BACK: i32 = 1008;
pub(crate) const PLACE: i32 = 1010;
pub(crate) const CLASS: &str = "WinRust.OpenPicker";

pub(crate) fn w(text: &str) -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() }

#[derive(Debug, PartialEq)]
pub enum Choice {
    File(PathBuf),
    Cancel,
    Windows,
}

pub(crate) struct View {
    pub(crate) dpi: i32,
    pub(crate) font: HFONT,
    pub(crate) glyphs: HFONT,
    pub(crate) surface: HBRUSH,
    pub(crate) rows: RefCell<Vec<listing::Row>>,
    pub(crate) visible: RefCell<Vec<usize>>,}

impl View {
    fn px(&self, x: i32) -> i32 { (x*self.dpi+48)/96 }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font);
            DeleteObject(self.glyphs);
            DeleteObject(self.surface);
        }
    }
}


mod window;
pub use window::named_folder;
use window::*;

unsafe fn run(h: HWND,v: &View,folder: PathBuf, filters:&[(&str,&str)], host:HWND) -> Choice {
    let Ok(reader)=listing::Reader::new(h as isize) else { return Choice::Windows };
    let control=|id| GetDlgItem(h,id);
    let set=|id,s:&str| { SetDlgItemTextW(h,id,w(s).as_ptr()); };
    let load=|path:PathBuf,accept:bool| {
        if path.as_os_str().is_empty() { return false; }
        set(STATUS,t!("Загрузка…","Loading…", ar: "جارٍ التحميل…",ja:"読み込み中…",pt:"Carregando…",zh:"加载中…", es: "Cargando…",tw:"載入中…", uk: "Завантаження…", de: "Wird geladen…"));
        EnableWindow(control(LIST),0);
        reader.request(path,accept)
    };
    let mut history=Vec::<PathBuf>::new();
    let mut current=PathBuf::new();
    let mut back=false;
    if !load(folder,false) { return Choice::Windows; }
    if !host.is_null() {
        // A second native Show can arrive while we are creating the controls.
        if IsWindowVisible(host)!=0 {
            let start=std::time::Instant::now();
            if ShowWindowAsync(host,SW_HIDE)==0 { return Choice::Windows; }
            while IsWindowVisible(host)!=0 {
                if start.elapsed().as_millis()>=100 { return Choice::Windows; }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        if IsWindow(host)==0 || SetTimer(h,1,500,None)==0 { return Choice::Windows; }
    }
    ShowWindow(h,SW_SHOWNORMAL);
    SetForegroundWindow(h);
    SetFocus(control(NAME));
    let mut m=MSG::default();
    while IsWindow(h)!=0 {
        let result=GetMessageW(&mut m,null_mut(),0,0);
        if result <= 0 {
            if result==0 { PostQuitMessage(m.wParam as i32); return Choice::Windows; }
            return Choice::Cancel;
        }
        if m.hwnd==h && m.message==READY {
            let Some(answer)=reader.next() else { continue };
            EnableWindow(control(LIST),1);
            match answer {
                listing::Result::File(p)=>return Choice::File(p),
                listing::Result::Folder(p,rows)=>{
                    if back { history.pop(); }
                    else if !current.as_os_str().is_empty() && current!=p { history.push(current); }
                    current=p;
                    set(LOCATION,&current.to_string_lossy());
                    set(NAME,"");
                    if GetWindowTextLengthW(control(QUERY))>0 { set(QUERY,""); }
                    *v.rows.borrow_mut()=rows;
                    refresh(h,v,filters);
                    EnableWindow(control(BACK),!history.is_empty() as _);
                }
                listing::Result::Failed=>{
                    if current.as_os_str().is_empty() { return Choice::Windows; }
                    set(LOCATION,&current.to_string_lossy());
                    set(STATUS,t!("Файл или папка недоступны","File or folder unavailable", ar: "الملف أو المجلد غير متوفر",ja:"ファイルまたはフォルダーが利用できません",pt:"Arquivo ou pasta indisponível",zh:"文件或文件夹不可用", es: "Archivo o carpeta no disponible",tw:"檔案或資料夾無法使用", uk: "Файл або тека недоступні", de: "Datei oder Ordner nicht verfügbar"));
                }
            }
            // a list or button disabled while it had the focus leaves none behind
            if GetFocus().is_null() && GetForegroundWindow()==h { SetFocus(control(LIST)); }
            back=false;
            continue;
        }
        let key=(m.message==WM_KEYDOWN || m.message==WM_SYSKEYDOWN) && (m.hwnd==h || IsChild(h,m.hwnd)!=0);
        let action=if m.message==ACTION && m.hwnd==h {
            Some(((m.wParam & 0xffff) as i32,(m.wParam>>16) as u32))
        } else if key && m.hwnd != control(TYPES) {
            let vk=m.wParam as u32;
            let mods=winrust_common::shortcuts::current_mods();
            let on_list=m.hwnd==control(LIST);
            match m.wParam as u16 {
                VK_ESCAPE=>Some((IDCANCEL,0)),
                VK_RETURN if m.lParam & (1<<30)!=0=>continue,
                VK_RETURN if m.hwnd==control(LOCATION)=>Some((LOCATION,0)),
                VK_RETURN if on_list=>Some((LIST,LBN_DBLCLK)),
                VK_RETURN if matches!(GetDlgCtrlID(m.hwnd),BACK|UP|NATIVE|IDCANCEL|1010..=1014)=>Some((GetDlgCtrlID(m.hwnd),0)),
                VK_RETURN=>Some((IDOK,0)),
                _=>match picker_shortcut(&winrust_common::shortcuts::snapshot(), vk, mods, on_list) {
                    Some(PickerKey::Up)=>Some((UP,0)),
                    Some(PickerKey::Refresh)=>Some((LOCATION,0)),
                    k @ Some(PickerKey::Address | PickerKey::Search)=>{
                        let c=control(if k==Some(PickerKey::Address) { LOCATION } else { QUERY });
                        SetFocus(c);SendMessageW(c,EM_SETSEL,0,-1);continue;
                    }
                    None=>None,
                },
            }
        } else { None };
        if let Some((id,event))=action {
            let path=match id {
                IDCANCEL=>return Choice::Cancel,
                NATIVE=>return Choice::Windows,
                QUERY if event==EN_CHANGE => { refresh(h,v,filters);continue; }
                TYPES if event==CBN_SELCHANGE => { refresh(h,v,filters);continue; }
                LIST if event==LBN_SELCHANGE || event==LBN_DBLCLK=>{
                    let idx=SendMessageW(control(LIST),LB_GETCURSEL,0,0) as usize;
                    let Some(&i)=v.visible.borrow().get(idx) else { continue };
                    let p=current.join(&v.rows.borrow()[i].name);
                    if event==LBN_SELCHANGE { set(NAME,&v.rows.borrow()[i].name);continue; }
                    Some((p,true))
                }
                BACK=>history.last().cloned().map(|p|(p,false)),
                UP=>current.parent().map(|p|(p.to_owned(),false)),
                1010..=1014=>Some((place(id-PLACE),false)),
                LOCATION|IDOK if event==0=>{
                    let value=text(control(if id==IDOK { NAME }else{ LOCATION }));
                    let target=value.trim().trim_matches('"');
                    if target.is_empty() || current.as_os_str().is_empty() { continue; }
                    Some((current.join(target),id==IDOK))
                }
                _=>None,
            };
            if let Some((path,accept))=path {
                back=id==BACK;
                if !load(path,accept) { return Choice::Windows; }
            }
        } else {
            if m.message==WM_TIMER && !host.is_null() && (IsWindow(host)==0 || IsWindowVisible(host)!=0) { return Choice::Windows; }
            if IsDialogMessageW(h,&m)==0 { TranslateMessage(&m);DispatchMessageW(&m); }
        }
    }
    Choice::Windows
}

/// Keep the last folder in this UI thread only. Do not feed an explicit switch
/// to the Windows dialog back into the companion.
pub fn choose(owner: HWND, spec: &str, fallback: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    thread_local! { static LAST: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }
    let start=LAST.with_borrow(Clone::clone);
    let file=match open(owner,start.as_deref(),spec,false) {
        Choice::Cancel=>return None,
        Choice::File(path)=>path,
        Choice::Windows=>{
            let prop=windows_sys::core::w!("WinRust.DirectPicker");
            let marked=!owner.is_null() && unsafe { SetPropW(owner,prop,owner) }!=0;
            let file=fallback();
            if marked { unsafe { RemovePropW(owner,prop); } }
            file?
        }
    };
    LAST.set(file.parent().map(Path::to_owned));
    Some(file)
}

// GetDpiForWindow first shipped in Windows 10 1607. The host tools still
// support earlier Windows 10 builds, so do not add a load-time dependency.
unsafe fn owner_dpi(owner: HWND) -> i32 {
    use windows_sys::{core::{s,w}, Win32::System::LibraryLoader::GetProcAddress};
    if let Some(f) = GetProcAddress(GetModuleHandleW(w!("user32.dll")), s!("GetDpiForWindow")) {
        let dpi = std::mem::transmute::<_, unsafe extern "system" fn(HWND) -> u32>(f)(owner);
        if dpi != 0 { return dpi as i32; }
    }
    let dc = GetDC(null_mut());
    let dpi = GetDeviceCaps(dc, LOGPIXELSX as i32);
    ReleaseDC(null_mut(), dc);
    dpi.max(96)
}

/// A local dialog disables its owner for the modal loop. For a foreign dialog the
/// host stays enabled but hidden while the companion owns the interaction.
pub fn open(owner: HWND, folder: Option<&Path>, spec: &str, external: bool) -> Choice {
    let filters=listing::filters(spec);
    if filters.is_empty() { return Choice::Windows; }
    unsafe {
        let instance=GetModuleHandleW(null());
        let class=w(CLASS);
        let wc=WNDCLASSW { lpfnWndProc:Some(wnd),hInstance:instance,lpszClassName:class.as_ptr(),
            hCursor:LoadCursorW(null_mut(),IDC_ARROW), ..Default::default() };
        if RegisterClassW(&wc)==0 && GetLastError()!=ERROR_CLASS_ALREADY_EXISTS { return Choice::Windows; }
        let mut area=MONITORINFO { cbSize:size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromWindow(owner,MONITOR_DEFAULTTONEAREST), &mut area)==0 { return Choice::Windows; }
        let r=area.rcWork;
        let dpi=owner_dpi(owner);
        let width=(860*dpi/96).min(r.right-r.left);
        let height=(570*dpi/96).min(r.bottom-r.top);
        let title=format!("{}  ·  WinRust Explorer",t!("Открыть","Open", ar: "فتح",ja:"開く",pt:"Abrir",zh:"打开", es: "Abrir",tw:"開啟", uk: "Відкрити", de: "Öffnen"));
        // Cross-process ownership attaches the input queues. Keep the host free
        // to process its hide request and its own validation messages.
        let (parent,host)=if external { (null_mut(),owner) } else { (owner,null_mut()) };
        let h=CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_CONTROLPARENT,class.as_ptr(),w(&title).as_ptr(),
            WS_POPUP|WS_CAPTION|WS_SYSMENU|WS_THICKFRAME|WS_CLIPCHILDREN,(r.left+r.right-width)/2,(r.top+r.bottom-height)/2,width,height,parent,null_mut(),instance,null());
        if h.is_null() { return Choice::Windows; }
        let font=|face:&str| CreateFontW(-15*dpi/96,0,0,0,400,0,0,0,DEFAULT_CHARSET as _,0,0,CLEARTYPE_QUALITY as _,0,w(face).as_ptr());
        let view=View { dpi,font:font(ui_face()),glyphs:font(icon_face()),surface:CreateSolidBrush(pal().bg),rows:RefCell::default(),visible:RefCell::default() };
        let dark=(!style().light()) as i32;
        DwmSetWindowAttribute(h,20,&dark as *const _ as _,4);
        SetWindowLongPtrW(h,GWLP_USERDATA,&view as *const _ as _);
        let disable=!external && !owner.is_null() && IsWindowEnabled(owner)!=0;
        if disable { EnableWindow(owner,0); }
        let result=if controls(h,&view,&filters) {
            run(h,&view,folder.map_or_else(home,Path::to_path_buf),&filters,host)
        } else { Choice::Windows };
        if disable { EnableWindow(owner,1); }
        if IsWindow(h)!=0 { DestroyWindow(h); }
        if !parent.is_null() && IsWindow(parent)!=0 { SetActiveWindow(parent); }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_shortcuts_follow_registry_and_protect_text_edits() {
        use winrust_common::shortcuts::{defaults, Action, Shortcut, MOD_CONTROL, MOD_SHIFT};
        let t = defaults();
        assert_eq!(picker_shortcut(&t, 0x08, 0, true), Some(PickerKey::Up));
        assert_eq!(picker_shortcut(&t, 0x08, 0, false), None);
        assert_eq!(picker_shortcut(&t, 0x74, 0, false), Some(PickerKey::Refresh));
        assert_eq!(picker_shortcut(&t, 0x4C, MOD_CONTROL, false), Some(PickerKey::Address));
        assert_eq!(picker_shortcut(&t, 0x46, MOD_CONTROL, false), Some(PickerKey::Search));

        let mut custom = t;
        custom[Action::ExplorerSearch as usize] = Shortcut::new(MOD_CONTROL | MOD_SHIFT, 0x46);
        assert_eq!(picker_shortcut(&custom, 0x46, MOD_CONTROL, false), None);
        assert_eq!(picker_shortcut(&custom, 0x46, MOD_CONTROL | MOD_SHIFT, false), Some(PickerKey::Search));
    }
}
