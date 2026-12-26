//! Scheduled tasks through the Task Scheduler COM API (ITaskService): no hidden PowerShell or schtasks.exe children,
//! which antivirus heuristics read as malware persistence (#519, #546, #603).
use std::path::Path;
use windows::Win32::Foundation::{VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::TaskScheduler::{ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_LOGON_SERVICE_ACCOUNT, TaskScheduler};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

/// When a task starts.
#[derive(Clone, Copy, PartialEq)]
pub enum When {
    /// At the user's sign-in.
    Logon,
    /// Only when something runs it (rtaskmgr re-launching itself elevated): parallel instances allowed.
    OnDemand,
    /// Every hour at this minute (0-59) when a network is up; one missed while the PC was off runs after the start (the SYSTEM updater).
    /// Not a boot trigger: that one does not fire after a Fast Startup shutdown.
    Hourly(u64),
}

/// Who it runs as: a user's SID with their interactive token, or None for SYSTEM.
pub struct Task<'a> {
    pub name: &'a str,
    pub exe: &'a Path,
    pub args: &'a str,
    pub user: Option<&'a str>,
    pub highest: bool,
    pub when: When,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Task<'_> {
    /// The task definition. Normal priority (4): the default 7 gives every child Low I/O priority (#486).
    pub fn xml(&self) -> String {
        let user = self.user.map(esc);
        let triggers = match (self.when, &user) {
            (When::Logon, Some(u)) => format!("<LogonTrigger><UserId>{u}</UserId></LogonTrigger>"),
            (When::Logon, None) => "<LogonTrigger/>".into(),
            (When::OnDemand, _) => String::new(),
            (When::Hourly(minute), _) => format!("<TimeTrigger><Repetition><Interval>PT1H</Interval></Repetition><StartBoundary>2000-01-01T00:{minute:02}:00</StartBoundary></TimeTrigger>"),
        };
        let principal = match &user {
            Some(u) => format!("<UserId>{u}</UserId><LogonType>InteractiveToken</LogonType>"),
            // no LogonType: the XML schema has no ServiceAccount value, Task Scheduler rejects it (0x80041318)
            None => "<UserId>S-1-5-18</UserId>".into(),
        };
        let level = if self.highest { "HighestAvailable" } else { "LeastPrivilege" };
        let (instances, limit, extra) = match self.when {
            When::OnDemand => ("Parallel", "PT0S", ""),
            When::Logon => ("IgnoreNew", "PT0S", ""),
            When::Hourly(_) => ("IgnoreNew", "PT2H", "<StartWhenAvailable>true</StartWhenAvailable><RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>"),
        };
        let args = if self.args.is_empty() { String::new() } else { format!("<Arguments>{}</Arguments>", esc(self.args)) };
        format!(
            r#"<?xml version="1.0" encoding="UTF-16"?><Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task"><Triggers>{triggers}</Triggers><Principals><Principal id="Author">{principal}<RunLevel>{level}</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>{instances}</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>{limit}</ExecutionTimeLimit><Priority>4</Priority>{extra}</Settings><Actions Context="Author"><Exec><Command>{}</Command>{args}</Exec></Actions></Task>"#,
            esc(&self.exe.to_string_lossy())
        )
    }

    /// Creates or replaces the task in the root folder.
    pub fn register(&self) -> Result<(), String> {
        let logon = if self.user.is_some() { TASK_LOGON_INTERACTIVE_TOKEN } else { TASK_LOGON_SERVICE_ACCOUNT };
        let v = VARIANT::default();
        unsafe { root()?.RegisterTask(&BSTR::from(self.name), &BSTR::from(self.xml()), TASK_CREATE_OR_UPDATE.0, &v, &v, logon, &v) }
            .map(|_| ())
            .map_err(|e| format!("task {}: {e}", self.name))
    }
}

fn root() -> Result<ITaskFolder, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED); // already initialized on this thread (either model) is fine
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let v = VARIANT::default();
        s.Connect(&v, &v, &v, &v).map_err(|e| e.to_string())?;
        s.GetFolder(&BSTR::from("\\")).map_err(|e| e.to_string())
    }
}

/// A logon task can survive the program it starts. Match the command as well as the task name.
pub fn launches(name: &str, exe: &Path) -> bool {
    let Ok(folder) = root() else { return false };
    let xml = unsafe { folder.GetTask(&BSTR::from(name)).and_then(|t| t.Xml()) };
    let command = format!("<Command>{}</Command>", esc(&exe.to_string_lossy()));
    xml.is_ok_and(|s| s.to_string().to_lowercase().contains(&command.to_lowercase()))
}

/// Starts a registered task now.
pub fn run(name: &str) -> Result<(), String> {
    unsafe { root()?.GetTask(&BSTR::from(name)).and_then(|t| t.Run(&VARIANT::default())) }.map(|_| ()).map_err(|e| format!("task {name}: {e}"))
}

/// Starts every enabled root-folder task whose name starts with `prefix`. Returns how many started.
pub fn run_prefix(prefix: &str) -> usize {
    let Ok(folder) = root() else { return 0 };
    let Ok(tasks) = (unsafe { folder.GetTasks(0) }) else { return 0 };
    let count = unsafe { tasks.Count() }.unwrap_or(0);
    let mut started = 0;
    for i in 1..=count {
        let Ok(t) = (unsafe { tasks.get_Item(&VARIANT::from(i)) }) else { continue };
        let Ok(name) = (unsafe { t.Name() }) else { continue };
        if !name.to_string().starts_with(prefix) {
            continue;
        }
        if unsafe { t.Enabled() }.ok() == Some(VARIANT_TRUE) && unsafe { t.Run(&VARIANT::default()) }.is_ok() {
            started += 1;
        }
    }
    started
}

/// Ends the running copies of a task: `delete` leaves them running (#1569).
pub fn stop(name: &str) -> Result<(), String> {
    unsafe { root()?.GetTask(&BSTR::from(name)).and_then(|t| t.Stop(0)) }.map_err(|e| format!("task {name}: {e}"))
}

/// Removes a task; a missing one is not an error worth reporting (callers ignore the result).
pub fn delete(name: &str) -> Result<(), String> {
    unsafe { root()?.DeleteTask(&BSTR::from(name), 0) }.map_err(|e| format!("task {name}: {e}"))
}

fn already_disabled(on: bool, code: u32) -> bool {
    !on && matches!(code, 0x80070002 | 0x80070003) // HRESULT_FROM_WIN32: file/path not found
}

/// Enables or disables a task without changing its definition.
pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    match unsafe { root()?.GetTask(&BSTR::from(name)) } {
        Ok(t) => unsafe { t.SetEnabled(if on { VARIANT_TRUE } else { VARIANT_FALSE }) },
        Err(e) if already_disabled(on, e.code().0 as u32) => Ok(()),
        Err(e) => Err(e),
    }.map_err(|e| format!("task {name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "creates a real scheduled task of the current user for a moment"]
    fn a_deleted_task_leaves_its_program_running_and_stop_ends_it() {
        let who = std::process::Command::new("whoami").args(["/user", "/fo", "csv", "/nh"]).output().unwrap();
        let sid = String::from_utf8_lossy(&who.stdout).trim().rsplit(',').next().unwrap().trim_matches('"').to_string();
        let name = format!("WinRust-test-stop-{}", std::process::id());
        let exe = std::env::temp_dir().join(format!("{name}.exe"));
        std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
        // Windows refuses to open the exe of a running program for writing
        let running = |want: bool| (0..50).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            std::fs::OpenOptions::new().write(true).open(&exe).is_err() == want
        });
        let task = Task { name: &name, exe: &exe, args: "-n 60 127.0.0.1", user: Some(&sid), highest: false, when: When::OnDemand };
        let start = || task.register().and_then(|_| run(&name));
        let first = start().map(|_| running(true));
        let stopped = stop(&name).map(|_| running(false));
        let _ = delete(&name);
        let again = start().map(|_| running(true));
        let deleted = delete(&name).map(|_| !running(false));
        let _ = std::process::Command::new("taskkill").args(["/f", "/im", &format!("{name}.exe")]).output();
        running(false);
        let _ = std::fs::remove_file(&exe);
        assert_eq!((first, stopped), (Ok(true), Ok(true)), "stop ends the program");
        assert_eq!((again, deleted), (Ok(true), Ok(true)), "delete alone does not");
    }

    /// TASK_VALIDATE_ONLY: Task Scheduler reads the definition and registers nothing.
    #[test]
    fn task_scheduler_accepts_the_hourly_definition() {
        use windows::Win32::System::TaskScheduler::TASK_VALIDATE_ONLY;
        let x = Task { name: "x", exe: Path::new(r"C:\x.exe"), args: "", user: None, highest: true, when: When::Hourly(59) }.xml();
        let v = VARIANT::default();
        // on success there is no task object to return, which the binding reports as an error with an S_OK code
        let check = |x: &str| match unsafe { root().unwrap().RegisterTask(&BSTR::from("WinRust-test-validate"), &BSTR::from(x), TASK_VALIDATE_ONLY.0, &v, &v, TASK_LOGON_SERVICE_ACCOUNT, &v) } {
            Err(e) if e.code().is_err() => Err(e),
            _ => Ok(()),
        };
        assert_eq!(check(&x), Ok(()));
        assert!(check(&x.replace("PT1H", "hourly")).is_err(), "a broken definition is refused");
    }

    #[test]
    fn xml_escapes_and_picks_the_settings() {
        let t = Task { name: "x", exe: Path::new(r"C:\A & B\x.exe"), args: "--overlay", user: Some("S-1-5-21-1"), highest: false, when: When::Logon };
        let x = t.xml();
        assert!(x.contains(r"<Command>C:\A &amp; B\x.exe</Command><Arguments>--overlay</Arguments>"));
        assert!(x.contains("<LogonTrigger><UserId>S-1-5-21-1</UserId></LogonTrigger>"));
        assert!(x.contains("<LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>"));
        assert!(x.contains("<Priority>4</Priority>"));
        let u = Task { name: "u", exe: Path::new(r"C:\u.exe"), args: "", user: None, highest: true, when: When::Hourly(7) }.xml();
        assert!(u.contains("<UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel>"));
        assert!(u.contains("<RunOnlyIfNetworkAvailable>true</RunOnlyIfNetworkAvailable>") && !u.contains("<Arguments>"));
        assert!(u.contains("<Interval>PT1H</Interval>") && u.contains("T00:07:00<") && u.contains("<ExecutionTimeLimit>PT2H</ExecutionTimeLimit>"));
        let d = Task { name: "d", exe: Path::new(r"C:\d.exe"), args: "", user: Some("S-1-5-21-1"), highest: true, when: When::OnDemand }.xml();
        assert!(d.contains("<Triggers></Triggers>") && d.contains("<MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>"));
    }
}

#[test]
fn missing_task_only_satisfies_disable() {
    for code in [0x80070002, 0x80070003] {
        assert!(already_disabled(false, code));
        assert!(!already_disabled(true, code));
    }
    assert!(!already_disabled(false, 0x80070005));
    assert!(!already_disabled(false, 0x800706ba));
}
