//! The pipe between `topbar --hook` (the user's rights) and the running bar (elevated). The client talks only to a
//! server that is this very exe: another program holding the name gets nothing and can answer nothing.
use super::{CAN_SHOW, Card, event, lock};
use std::io::{Read, Write};
use std::os::windows::{fs::OpenOptionsExt, io::{AsRawHandle, FromRawHandle}};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree},
    Security::{
        Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW},
        GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION},
    System::{
        Pipes::{ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PeekNamedPipe},
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    },
};

const MAX: usize = 1 << 20;
/// Under the 120 s the hook entry allows, so the bar always answers first.
const WAIT: Duration = Duration::from_secs(110);
const CLIENTS: usize = 16;
static NEXT: AtomicU64 = AtomicU64::new(1);
static OPEN: AtomicUsize = AtomicUsize::new(0);

fn name() -> String {
    let mut session = 0;
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
    let test = if cfg!(test) { "-test" } else { "" };
    format!(r"\\.\pipe\winrust-topbar-agent-{session}{test}")
}

/// `topbar --hook`: the event from stdin to the bar; for a permission request its answer to stdout. Always quiet on
/// failure: Claude Code then asks in the terminal as if we were not there.
pub(crate) fn hook() {
    let mut text = String::new();
    if std::io::stdin().take(MAX as u64).read_to_string(&mut text).is_err() {
        return;
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')) else { return };
    let asks = value.get("hook_event_name").and_then(|v| v.as_str()) == Some("PermissionRequest");
    if let Some(out) = send(&(value.to_string() + "\n"), asks).and_then(|r| event::decision(&r)) {
        print!("{out}");
    }
}

/// One event to the bar, and its word back when `asks`.
fn send(line: &str, asks: bool) -> Option<String> {
    let mut open = std::fs::OpenOptions::new();
    open.read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION);
    let mut tries = 0;
    let mut pipe = loop {
        match open.open(name()) {
            Ok(p) => break p,
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && tries < 20 => tries += 1,
            Err(_) => return None,
        }
        std::thread::sleep(Duration::from_millis(15));
    };
    if !served_by_us(pipe.as_raw_handle() as HANDLE) || pipe.write_all(line.as_bytes()).is_err() || !asks {
        return None;
    }
    let mut reply = String::new();
    let _ = pipe.take(16).read_to_string(&mut reply); // the bar closes its end after the word
    Some(reply)
}

fn served_by_us(pipe: HANDLE) -> bool {
    unsafe {
        let mut pid = 0;
        if GetNamedPipeServerProcessId(pipe, &mut pid) == 0 {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        let ours = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase());
        ok != 0 && ours.is_ok_and(|o| o == String::from_utf16_lossy(&path[..len as usize]).to_lowercase())
    }
}

/// SYSTEM, administrators and this user; None if the user cannot be told (then no pipe at all).
fn security() -> Option<SECURITY_ATTRIBUTES> {
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut buf = [0u64; 32];
        let mut need = 0;
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32, &mut need);
        CloseHandle(token);
        let mut sid = std::ptr::null_mut();
        if ok == 0 || ConvertSidToStringSidW((*(buf.as_ptr() as *const TOKEN_USER)).User.Sid, &mut sid) == 0 {
            return None;
        }
        let len = (0..).take_while(|&i| *sid.add(i) != 0).count();
        let user = String::from_utf16_lossy(std::slice::from_raw_parts(sid, len));
        LocalFree(sid.cast());
        let sddl: Vec<u16> = format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{user})").encode_utf16().chain([0]).collect();
        let mut sd = std::ptr::null_mut();
        // never freed: it lives as long as the server, i.e. the process
        (ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut sd, std::ptr::null_mut()) != 0)
            .then_some(SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 })
    }
}

/// Starts the server once. `wake` repaints the island after something changed.
pub(crate) fn serve(wake: fn()) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Relaxed) {
        return;
    }
    let started = std::thread::Builder::new().spawn(move || {
        let Some(sa) = security() else { return };
        let wide: Vec<u16> = name().encode_utf16().chain([0]).collect();
        let mut first = FILE_FLAG_FIRST_PIPE_INSTANCE;
        loop {
            let h = unsafe { CreateNamedPipeW(wide.as_ptr(), PIPE_ACCESS_DUPLEX | first, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 64, 1 << 16, 0, &sa) };
            if h == INVALID_HANDLE_VALUE {
                std::thread::sleep(Duration::from_secs(5)); // the name is taken: try again later
                continue;
            }
            first = 0;
            let connected = unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
            let pipe = unsafe { std::fs::File::from_raw_handle(h as _) };
            if !connected || OPEN.load(Relaxed) >= CLIENTS {
                continue;
            }
            OPEN.fetch_add(1, Relaxed);
            let ok = std::thread::Builder::new().spawn(move || {
                handle(pipe, wake);
                OPEN.fetch_sub(1, Relaxed);
            });
            if ok.is_err() {
                OPEN.fetch_sub(1, Relaxed);
            }
        }
    });
    if started.is_err() {
        STARTED.store(false, Relaxed);
    }
}

/// Bytes waiting; None once the other end is gone.
fn waiting(pipe: &std::fs::File) -> Option<u32> {
    let mut n = 0;
    let ok = unsafe { PeekNamedPipe(pipe.as_raw_handle() as HANDLE, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut n, std::ptr::null_mut()) };
    (ok != 0).then_some(n)
}

/// One line, within two seconds: a client that says nothing does not keep a thread.
fn read_line(pipe: &mut std::fs::File) -> Option<String> {
    let (mut out, mut chunk) = (Vec::new(), [0u8; 4096]);
    let until = Instant::now() + Duration::from_secs(2);
    while out.last() != Some(&b'\n') {
        if out.len() > MAX || Instant::now() > until {
            return None;
        }
        if waiting(pipe)? == 0 {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        let n = pipe.read(&mut chunk).ok()?;
        out.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8(out).ok()
}

fn handle(mut pipe: std::fs::File, wake: fn()) {
    let Some(e) = read_line(&mut pipe).and_then(|l| event::parse(&l)) else { return };
    let now = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() };
    let (tx, rx) = channel();
    let id = NEXT.fetch_add(1, Relaxed);
    let asks = e.name == "PermissionRequest" && event::answerable(&e.tool) && CAN_SHOW.load(Relaxed);
    let carded = apply(&mut lock(), e, now, asks.then_some((id, tx)));
    wake();
    if !carded {
        return; // closing the pipe is "no answer"
    }
    let until = Instant::now() + WAIT;
    let reply = loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(r) => break r,
            Err(RecvTimeoutError::Disconnected) => break "",
            // the hook was ended (answered in the terminal, the session closed), nobody can see the card, or time is up
            Err(RecvTimeoutError::Timeout) if waiting(&pipe).is_none() || !CAN_SHOW.load(Relaxed) || Instant::now() > until => break "",
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    let mut a = lock();
    if a.card.as_ref().is_some_and(|c| c.id == id) {
        a.card = None;
    }
    drop(a);
    if !reply.is_empty() && pipe.write_all(reply.as_bytes()).is_ok() {
        unsafe { FlushFileBuffers(pipe.as_raw_handle() as HANDLE) };
    }
    wake();
}

/// What an event changes; true if it put up a card. `ask` is the card's id and answer channel.
fn apply(a: &mut super::Agent, e: event::Event, now: u64, ask: Option<(u64, std::sync::mpsc::Sender<&'static str>)>) -> bool {
    // answered in the terminal: the call ran, or the turn is over
    let settled = a.card.as_ref().is_some_and(|c| {
        c.ask.session == e.session
            && (matches!(e.name.as_str(), "Stop" | "UserPromptSubmit" | "SessionEnd") || (e.name.starts_with("PostToolUse") && c.ask.tool == e.tool && c.ask.input == e.input))
    });
    if settled {
        a.card = None;
    }
    match e.name.as_str() {
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" | "PostToolUseFailure" => a.working = Some((event::line(&e), e.session, now)),
        "Stop" | "SessionEnd" => {
            if a.working.as_ref().is_some_and(|w| w.1 == e.session) {
                a.working = None;
            }
            if e.name == "Stop" {
                a.notice = Some(format!("{} · {}", e.project, t!("готово", "done", ar: "تم", zh: "完成", tw: "完成", es: "listo", uk: "готово", de: "fertig")));
            }
        }
        "PermissionRequest" => {
            // shortcut: one card at a time, a second request stays in its terminal; queue them when that gets in the way
            if let (Some((id, reply)), None) = (ask, &a.card) {
                a.card = Some(Card { id, ask: e, shown: 0, fits: false, reply });
                return true;
            }
        }
        _ => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real pipe: its access list, the client's look at who serves it, the answer's way back.
    #[test]
    fn a_click_reaches_the_hook() {
        serve(|| {});
        CAN_SHOW.store(true, Relaxed);
        let ask = "{\"hook_event_name\":\"PermissionRequest\",\"session_id\":\"pipe\",\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"ls\"}}\n";
        let client = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100)); // the server thread makes the pipe
            send(ask, true)
        });
        let until = Instant::now() + Duration::from_secs(5);
        while lock().card.is_none() {
            assert!(Instant::now() < until, "no card");
            std::thread::sleep(Duration::from_millis(10));
        }
        super::super::answer("allow", 0); // not on screen yet: ignored
        assert!(lock().card.is_some());
        super::super::answer("deny", 0);
        assert_eq!(client.join().unwrap().as_deref(), Some("deny"));
    }

    #[test]
    fn a_card_goes_when_the_terminal_answered() {
        let mut a = super::super::Agent { card: None, working: None, notice: None };
        let e = |name: &str, cmd: &str| event::Event { name: name.into(), session: "s".into(), project: "p".into(), tool: "Bash".into(), input: serde_json::json!({ "command": cmd }) };
        let (tx, _rx) = channel();
        assert!(apply(&mut a, e("PermissionRequest", "ls"), 1, Some((1, tx.clone()))));
        assert!(!apply(&mut a, e("PermissionRequest", "rm"), 1, Some((2, tx))), "one at a time");
        apply(&mut a, e("PostToolUse", "other"), 2, None);
        assert!(a.card.is_some(), "another call's end is not this one's");
        apply(&mut a, e("PostToolUse", "ls"), 3, None);
        assert!(a.card.is_none() && a.working.is_some());
        apply(&mut a, e("Stop", "ls"), 4, None);
        assert!(a.working.is_none() && a.notice.is_some());
    }
}
