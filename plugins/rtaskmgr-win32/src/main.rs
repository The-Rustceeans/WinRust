#![windows_subsystem = "windows"]
#[macro_use]
extern crate winrust_common;
mod app;
mod boost;
mod data;
mod draw;
mod events;
mod gpu;
mod hw;
mod model;
mod net;
mod perf;
mod res;
mod restart;
mod single;
mod startup;
mod store;
mod suspect;
mod sys;
mod tray_icon;
mod typeahead;
mod ui;

use app::*;
use data::*;
use model::*;
use native_windows_gui as nwg;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    time::{Duration, Instant},
};
use ui::*;
use winapi::um::winuser::*;

/// Самопроверка ETW: сессия + трафик через localhost + чтение счётчиков своего процесса. Результат — в файл.
fn net_selftest(out: &str) {
    use std::io::{Read, Write};
    let report = (|| -> Result<String, String> {
        let ses = net::start().ok_or(t!("не удалось запустить ETW-сессию (нужны права администратора)", "could not start the ETW session (administrator rights needed)", ar: "تعذر بدء جلسة ETW (يلزم حقوق المسؤول)", ja: "ETW セッションを開始できませんでした (管理者権限が必要です)", pt: "não foi possível iniciar a sessão ETW (são necessários direitos de administrador)", zh: "无法启动 ETW 会话（需要管理员权限）", es: "no se pudo iniciar la sesión ETW (se necesitan permisos de administrador)", de: "ETW-Sitzung konnte nicht gestartet werden (Administratorrechte erforderlich)", fr: "impossible de démarrer la session ETW (droits d’administrateur requis)", tr: "ETW oturumu başlatılamadı (yönetici izni gerekiyor)", tw: "無法啟動 ETW 工作階段（需要系統管理員權限）", uk: "не вдалося запустити сеанс ETW (потрібні права адміністратора)", it: "impossibile avviare la sessione ETW (servono i diritti di amministratore)"))?;
        std::thread::sleep(Duration::from_millis(500));
        let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = l.local_addr().map_err(|e| e.to_string())?;
        let srv = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = vec![0u8; 100_000];
            let mut got = 0;
            while got < 200_000 {
                match c.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => got += n,
                }
            }
        });
        let mut c = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
        c.write_all(&vec![7u8; 200_000]).map_err(|e| e.to_string())?;
        drop(c);
        let _ = srv.join();
        std::thread::sleep(Duration::from_secs(2));
        let me = std::process::id();
        let all = net::drain();
        net::stop(ses);
        let (rx, tx) = all.get(&me).copied().unwrap_or((0, 0));
        Ok(tf!("pid={me} принято={rx} отправлено={tx} процессов_в_данных={}", "pid={me} received={rx} sent={tx} processes_in_data={}", ja: "pid={me} 受信={rx} 送信={tx} データ内のプロセス={}", pt: "pid={me} recebido={rx} enviado={tx} processos_nos_dados={}", zh: "pid={me} received={rx} sent={tx} processes_in_data={}", es: "pid={me} recibido={rx} enviado={tx} procesos_en_datos={}", de: "pid={me} empfangen={rx} gesendet={tx} Prozesse_in_Daten={}", tr: "pid={me} alınan={rx} gönderilen={tx} veri_işlemleri={}", tw: "pid={me} 已接收={rx} 已傳送={tx} 資料中的處理程序數={}", uk: "pid={me} отримано={rx} надіслано={tx} процесів_у_даних={}", it: "pid={me} ricevuti={rx} inviati={tx} processi_nei_dati={}", all.len()))
    })();
    let _ = std::fs::write(out, report.unwrap_or_else(|e| tf!("ОШИБКА: {e}", "ERROR: {e}", ar: "خطأ: {e}", ja: "エラー: {e}", pt: "ERRO: {e}", zh: "错误：{e}", es: "ERROR: {e}", de: "FEHLER: {e}", fr: "ERREUR : {e}", tr: "HATA: {e}", tw: "錯誤：{e}", uk: "ПОМИЛКА: {e}", it: "ERRORE: {e}")));
}

/// (Re)registers the global "show the task manager" hotkey from the shortcut settings (none = off).
/// Если диспетчер уже запущен (именованный мьютекс жив), показывает его окно (даже спрятанное в трей) и возвращает true.
/// Мьютекс держится до конца процесса: его хэндл намеренно не закрываем.
fn bring_running_forward(hidden: bool) -> bool {
    use winapi::um::{errhandlingapi::GetLastError, synchapi::CreateMutexW};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        CreateMutexW(std::ptr::null_mut(), 0, w("Local\\RTaskMgrWindow").as_ptr());
        if GetLastError() != winapi::shared::winerror::ERROR_ALREADY_EXISTS {
            return false;
        }
        if hidden {
            return true; // автозагрузка, а диспетчер уже открыт: второй значок в трее не нужен
        }
        let title = w(t!("Диспетчер задач", "Task Manager", ar: "إدارة المهام", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器", es: "Administrador de tareas", de: "Task-Manager", fr: "Gestionnaire des tâches", tr: "Görev Yöneticisi", tw: "工作管理員", uk: "Диспетчер завдань", it: "Gestione attività"));
        let h = FindWindowW(w("NativeWindowsGuiWindow").as_ptr(), title.as_ptr());
        if h.is_null() {
            return false; // окна не нашли (у первой копии другой язык): лучше второе окно, чем никакого
        }
        ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOWNA }); // SW_SHOW: see single::activate_existing
        winrust_common::fg::force(h as _); // a plain SetForegroundWindow is refused over another app's window (#272)
        true
    }
}

fn main() {
    winrust_common::launch::trust_env();
    if let Some(i) = winrust_common::launch::args().position(|a| a == "--net-selftest") {
        if let Some(out) = winrust_common::launch::args().nth(i + 1) {
            return net_selftest(&out);
        }
    }
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    // установщик при удалении: вернуть всё, что включили на странице «Ускорение» (код выхода 1 = что-то не вернулось)
    if args.first().is_some_and(|a| a == "--undo-speed") {
        let errs = boost::undo_all();
        for e in &errs {
            eprintln!("{e}");
        }
        std::process::exit(!errs.is_empty() as i32);
    }
    // повторный вызов с правами администратора из start_real_taskmgr: только открыть системный диспетчер
    if args.first().is_some_and(|a| a == "--real-taskmgr") {
        sys::start_real_taskmgr(&args[1..].join(" "), false);
        return;
    }
    // Без прав администратора диспетчер не закроет защищённые процессы (Malwarebytes и т.п.): перезапускаемся через
    // задачу планировщика — с правами и без UAC. "--tray" передаём файлом: у задачи нет аргументов.
    let tray_flag = store::dir().join("tray.flag");
    if !sys::is_admin() {
        if args.iter().any(|a| a == "--tray") {
            let _ = std::fs::create_dir_all(store::dir());
            let _ = std::fs::write(&tray_flag, "");
        }
        if sys::run_elevated_task() && single::appeared(Duration::from_secs(5)) {
            return;
        }
        let _ = std::fs::remove_file(&tray_flag);
    }
    // Только один экземпляр: второй запуск (Ctrl+Shift+Esc, ярлык, «Параметры» → автозагрузка) поднимает уже
    // открытое окно. Из автозагрузки — молча выходим, чтобы вход в систему не открывал окно сам.
    // Мьютекс берём после перезапуска с правами администратора: иначе его держал бы промежуточный процесс.
    let title = t!("Диспетчер задач", "Task Manager", ar: "إدارة المهام", ja: "タスク マネージャー", pt: "Gerenciador de Tarefas", zh: "任务管理器", es: "Administrador de tareas", de: "Task-Manager", fr: "Gestionnaire des tâches", tr: "Görev Yöneticisi", tw: "工作管理員", uk: "Диспетчер завдань", it: "Gestione attività");
    if !single::claim() {
        // consumed here too: a flag left behind would keep every later launch hidden
        let from_tray = sys::is_admin() && std::fs::remove_file(&tray_flag).is_ok();
        if !args.iter().any(|a| a == "--tray") && !from_tray && !tray_flag.exists() {
            single::activate_existing(title);
        }
        return;
    }
    let ifeo = sys::taskmgr_args(&args); // Some = нас запустили вместо taskmgr.exe
    // Мы подменяем системный диспетчер: если упадём, Ctrl+Shift+Esc не должен остаться без ответа.
    // (panic = "abort" всё равно сначала вызывает этот хук.)
    let fallback_args = ifeo.clone().unwrap_or_default();
    std::panic::set_hook(Box::new(move |info| {
        winrust_common::crash::record(&store::dir().join("crash.log"), info);
        sys::start_real_taskmgr(&fallback_args, true);
    }));
    let hidden = args.iter().any(|a| a == "--tray") || (sys::is_admin() && std::fs::remove_file(&tray_flag).is_ok()); // запуск из автозагрузки: сразу в трей
    if bring_running_forward(hidden) {
        return; // одно окно, как у системного диспетчера: каждый Ctrl+Shift+Esc не плодит копии (#172)
    }
    nwg::enable_visual_styles();
    nwg::init().expect("не удалось инициализировать Win32");
    let scale = nwg::scale_factor();
    let mut font = nwg::Font::default();
    nwg::Font::builder().family("Segoe UI").size(17).build(&mut font).unwrap();
    nwg::Font::set_global_default(Some(font));

    store::trim_history(10_080);
    let cfg = store::load();
    // `taskmgr /0 /startup` (так «Параметры» открывают автозагрузку) — сразу на эту страницу
    let startup_asked = ifeo.as_deref().is_some_and(|a| a.to_lowercase().contains("/startup"));
    let page = if startup_asked { Page::Startup } else { NAV.get(cfg.view).map_or(Page::Processes, |n| n.0) };

    // иконки из ресурса exe (id 1); если ресурса нет — системная
    let embed = nwg::EmbedResource::load(None).ok();
    let load_icon = |out: &mut nwg::Icon, size: (u32, u32)| {
        let ok = embed.as_ref().is_some_and(|e| nwg::Icon::builder().source_embed(Some(e)).source_embed_id(1).size(Some(size)).build(out).is_ok());
        if !ok {
            nwg::Icon::builder().source_system(Some(nwg::OemIcon::Information)).build(out).unwrap();
        }
    };
    let (mut icon_big, mut tray_icon) = (nwg::Icon::default(), nwg::Icon::default());
    load_icon(&mut icon_big, (32, 32));
    load_icon(&mut tray_icon, (16, 16));

    let mut win = nwg::Window::default();
    nwg::Window::builder()
        .flags(nwg::WindowFlags::MAIN_WINDOW)
        .icon(Some(&icon_big))
        .size((cfg.size.0 as i32, cfg.size.1 as i32))
        .position(single::usable_position(cfg.pos, cfg.size.0 as i32, scale))
        .title(title)
        .build(&mut win)
        .unwrap();
    // метка окна: по ней второй запуск находит это окно, не открывая доступ к процессу (UAC-граница)
    if let Some(h) = win.handle.hwnd() {
        single::mark_window(h);
    }
    let fonts = Fonts::new(scale);
    let cue = search_placeholder();
    let search = new_search_edit(win.handle.hwnd().unwrap(), cue, Some(fonts.get(Font::Ui)));
    // поле ввода окна «Запустить новую задачу»: контрол создаётся сразу, показывается по требованию
    let mut run_input = nwg::TextInput::default();
    nwg::TextInput::builder()
        .parent(&win)
        .placeholder_text(Some(t!("например, notepad.exe", "e.g. notepad.exe", ar: "مثال: notepad.exe", ja: "例: notepad.exe", pt: "por exemplo, notepad.exe", zh: "例如 notepad.exe", es: "p. ej., notepad.exe", tw: "例如 notepad.exe", uk: "наприклад, notepad.exe", fr: "p. ex. notepad.exe", de: "z. B. notepad.exe", tr: "ör. notepad.exe", it: "es. notepad.exe")))
        .flags(nwg::TextInputFlags::TAB_STOP)
        .position((0, 0))
        .size((200, 22))
        .build(&mut run_input)
        .unwrap();
    #[allow(deprecated)] // the plain WM_TIMER is all a 1-second refresh needs; AnimationTimer runs its own thread
    let mut timer = nwg::Timer::default();
    #[allow(deprecated)]
    nwg::Timer::builder().parent(&win).interval(1000).stopped(false).build(&mut timer).unwrap();
    let mut tray = nwg::TrayNotification::default();
    nwg::TrayNotification::builder().parent(&win).icon(Some(&tray_icon)).tip(Some(t!("Диспетчер задач (Rust)", "Task Manager (Rust)", ar: "إدارة المهام (Rust)", ja: "タスク マネージャー (Rust)", pt: "Gerenciador de Tarefas (Rust)", zh: "任务管理器（Rust）", es: "Administrador de tareas (Rust)", de: "Task-Manager (Rust)", fr: "Gestionnaire des tâches (Rust)", tr: "Görev Yöneticisi (Rust)", tw: "工作管理員（Rust）", uk: "Диспетчер завдань (Rust)", it: "Gestione attività (Rust)"))).build(&mut tray).unwrap();

    let ui = Ui {
        page,
        nav_open: false,
        th: ui::current_theme(true),
        last_style: winrust_common::style::style(),
        rows: vec![],
        sel: None,
        hold: None,
        hover_list: false,
        expanded: HashSet::new(),
        sorts: HashMap::from([(Page::Processes, (cfg.sort.min(7), cfg.desc))]),
        search: String::new(),
        hit: Hit::None,
        mouse: (0, 0),
        scroll: 0.0,
        drag: None,
        perf_sel: draw::PerfKind::Cpu,
        toast: None,
        tip: None,
        lay: None,
        last_click: None,
        col_drag: None,
        head_drag: None,
        run: false,
    };
    let app = Rc::new(App {
        win,
        search,
        run_input,
        timer,
        tray,
        tray_icon,
        tray_meter: RefCell::new(tray_icon::TrayCpuMeter::new()),
        icon_big,
        data: RefCell::new(Data::new(cfg.clone())),
        ui: RefCell::new(ui),
        fonts,
        scale,
        edit_brush: Cell::new(0),
        search_rect: Cell::new(R::new(0, 0, 0, 0)),
        search_cue: Cell::new(cue),
        run_rect: Cell::new(R::new(0, 0, 0, 0)),
        last_tick: Cell::new(Instant::now()),
        painted: RefCell::default(),
        dress: Cell::default(),
        gathering: Cell::new(false),
        gathered: std::sync::mpsc::channel(),
        startup_asked: Cell::new(0),
        startup_got: Cell::new(0),
        startup_read: std::sync::mpsc::channel(),
    });
    app.apply_theme();
    app.update_tray_meter();
    match page {
        Page::Startup => app.load_startup(),
        Page::History => app.data.borrow_mut().load_history(),
        _ => {}
    }
    app.rebuild();
    events::run_loop(app, !hidden);
}
