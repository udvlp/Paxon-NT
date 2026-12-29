//! The Windows side: the service of the service control manager (`PaxonCore`) for the system
//! service, a task of the task scheduler at the user's logon for the user service.
//!
//! Run as a service (`--service`), the main thread hands itself to the service control
//! manager (`StartServiceCtrlDispatcherW`), which runs the core on a thread of its own
//! ([`service_main`]); a stop, or the shutdown of the system (pre-shutdown, with time to keep
//! the links), ends the core as a client would ([`crate::session::end`]). Started otherwise
//! with `--service` (the user's task), the core runs as it is, without a console of its own.

use std::ffi::c_void;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_CALL_NOT_IMPLEMENTED, ERROR_FAILED_SERVICE_CONTROLLER_CONNECT,
    ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST, ERROR_SERVICE_EXISTS,
    ERROR_SERVICE_NOT_ACTIVE, ERROR_SERVICE_SPECIFIC_ERROR, NO_ERROR,
};
use windows_sys::Win32::Storage::FileSystem::DELETE;
use windows_sys::Win32::System::Console::{FreeConsole, GetConsoleProcessList};
use windows_sys::Win32::System::Services::*;

use super::{
    DESCRIPTION, DISPLAY_NAME, Manage, RESTART_SECS, STOP_SECS, Scope, Setup, TASK_NAME,
    WINDOWS_NAME, command,
};
use paxon_base::paths::{REQUEST_FILE, WINDOWS_HELPER, system_data};

type Run = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// The service of the update helper ([`crate::upgrade`]).
const HELPER: &str = WINDOWS_HELPER;
const HELPER_DISPLAY: &str = "Paxon NT Core Update";
const HELPER_DESCRIPTION: &str =
    "Installs a newer release of Paxon NT when a window on another computer asks the core for it.";
/// The default security descriptor of a service, and for LocalService (`LS`) to start it
/// (`RP`) and ask how it is (`CC LC SW LO RC`).
const HELPER_SDDL: &str = "D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)\
                           (A;;CCLCSWLOCRRC;;;IU)(A;;CCLCSWLOCRRC;;;SU)(A;;CCLCSWRPLORC;;;LS)";

/// The core to run as the service, and its result.
static RUN: Mutex<Option<Run>> = Mutex::new(None);
static RESULT: Mutex<Option<Result<(), String>>> = Mutex::new(None);
/// The handle of the service's status (null outside the service).
static STATUS: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static CHECKPOINT: AtomicU32 = AtomicU32::new(0);

/// The account of the system service.
const ACCOUNT: &str = r"NT AUTHORITY\LocalService";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn last_error() -> io::Error {
    io::Error::last_os_error()
}

fn is(e: &io::Error, code: u32) -> bool {
    e.raw_os_error() == i32::try_from(code).ok()
}

/// Runs `run` as the service; not started by the service control manager (the user's
/// task, or by hand), as it is.
pub fn dispatch(run: Run) -> Result<(), String> {
    *RUN.lock().unwrap_or_else(|e| e.into_inner()) = Some(run);
    let mut name = wide(WINDOWS_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW { lpServiceName: std::ptr::null_mut(), lpServiceProc: None },
    ];
    // SAFETY: a table ended by nulls, alive until the dispatcher returns
    if unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) } == 0 {
        let e = last_error();
        if !is(&e, ERROR_FAILED_SERVICE_CONTROLLER_CONNECT) {
            return Err(format!("service control manager: {e}"));
        }
        let run = RUN.lock().unwrap_or_else(|e| e.into_inner()).take();
        hide_console();
        return run.map_or(Ok(()), |r| r());
    }
    RESULT.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or(Ok(()))
}

/// A console made for this program alone (the task starts it with one) goes away; one shared
/// with a shell stays.
fn hide_console() {
    let mut pids = [0u32; 2];
    // SAFETY: a live buffer of two entries
    if unsafe { GetConsoleProcessList(pids.as_mut_ptr(), 2) } == 1 {
        // SAFETY: no arguments
        unsafe { FreeConsole() };
    }
}

fn set_status(state: u32, exit: Option<u32>, wait_ms: u32) {
    let handle = STATUS.load(Ordering::SeqCst);
    if handle.is_null() {
        return;
    }
    let accepted =
        if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_PRESHUTDOWN } else { 0 };
    let pending = state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING;
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: accepted,
        dwWin32ExitCode: if exit.is_some() { ERROR_SERVICE_SPECIFIC_ERROR } else { NO_ERROR },
        dwServiceSpecificExitCode: exit.unwrap_or(0),
        dwCheckPoint: if pending { CHECKPOINT.fetch_add(1, Ordering::SeqCst) + 1 } else { 0 },
        dwWaitHint: wait_ms,
    };
    // SAFETY: the handle of this service and a live status
    unsafe { SetServiceStatus(handle, &status) };
}

/// Whether this process runs as a service of the service control manager.
pub fn in_service() -> bool {
    !STATUS.load(Ordering::SeqCst).is_null()
}

/// Whether the service of the update helper is there.
pub fn helper_installed() -> bool {
    manager(SC_MANAGER_CONNECT)
        .and_then(|scm| open_named(&scm, HELPER, SERVICE_QUERY_STATUS))
        .is_ok_and(|s| s.is_some())
}

/// Starts the update helper (the core's account may: see [`install_helper`]).
pub fn start_helper() -> Result<(), String> {
    let scm = manager(SC_MANAGER_CONNECT)?;
    let service = open_named(&scm, HELPER, SERVICE_START)?.ok_or("no update helper")?;
    // SAFETY: an open service, no arguments
    if unsafe { StartServiceW(service.0, 0, std::ptr::null()) } == 0 {
        let e = last_error();
        if !is(&e, ERROR_SERVICE_ALREADY_RUNNING) {
            return Err(format!("{HELPER}: {e}"));
        }
    }
    Ok(())
}

/// The update helper's service: LocalSystem, started on demand, `paxon-core.exe
/// --apply-update` on the request file in the data folder. Its security descriptor is the
/// default one of a service and lets LocalService (the core) start it and ask how it is.
fn install_helper() -> Result<(), String> {
    let scm = manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let request = system_data().join(REQUEST_FILE);
    let line = wide(&format!(
        "{} --apply-update {}",
        super::quote_windows(&program.to_string_lossy()),
        super::quote_windows(&request.to_string_lossy())
    ));
    let display = wide(HELPER_DISPLAY);
    let name = wide(HELPER);
    // SAFETY: an open manager and NUL-terminated strings; no account: LocalSystem
    let created = unsafe {
        CreateServiceW(
            scm.0,
            name.as_ptr(),
            display.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_DEMAND_START,
            SERVICE_ERROR_NORMAL,
            line.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    let service = if created.is_null() {
        let e = last_error();
        if !is(&e, ERROR_SERVICE_EXISTS) {
            return Err(denied(e));
        }
        let service =
            open_named(&scm, HELPER, SERVICE_ALL_ACCESS)?.ok_or("the helper went away")?;
        let system = wide("LocalSystem");
        // SAFETY: an open service and NUL-terminated strings
        let changed = unsafe {
            ChangeServiceConfigW(
                service.0,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_DEMAND_START,
                SERVICE_ERROR_NORMAL,
                line.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                system.as_ptr(),
                std::ptr::null(),
                display.as_ptr(),
            )
        };
        if changed == 0 {
            return Err(denied(last_error()));
        }
        service
    } else {
        Handle(created)
    };
    let mut description = wide(HELPER_DESCRIPTION);
    let d = SERVICE_DESCRIPTIONW { lpDescription: description.as_mut_ptr() };
    // SAFETY: an open service and the structure of the level, alive here
    if unsafe {
        ChangeServiceConfig2W(service.0, SERVICE_CONFIG_DESCRIPTION, (&raw const d).cast())
    } == 0
    {
        return Err(format!("{HELPER}: {}", last_error()));
    }
    drop(service);
    command(&system_tool("sc.exe"), &["sdset", HELPER, HELPER_SDDL]).map(|_| ())
}

/// Removes the update helper's service, if there is one.
fn uninstall_helper() -> Result<(), String> {
    let scm = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open_named(&scm, HELPER, DELETE)? else { return Ok(()) };
    // SAFETY: an open service
    if unsafe { DeleteService(service.0) } == 0 {
        return Err(format!("{HELPER}: {}", last_error()));
    }
    Ok(())
}

/// The core listens: the service runs.
pub fn ready() {
    set_status(SERVICE_RUNNING, None, 0);
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut windows_sys::core::PWSTR) {
    let name = wide(WINDOWS_NAME);
    // SAFETY: a NUL-terminated name; the handler lives as long as the program
    let handle =
        unsafe { RegisterServiceCtrlHandlerExW(name.as_ptr(), Some(handler), std::ptr::null()) };
    if handle.is_null() {
        return;
    }
    STATUS.store(handle, Ordering::SeqCst);
    set_status(SERVICE_START_PENDING, None, 30_000);
    let run = RUN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let result = run.map_or(Ok(()), |r| r());
    // a failure is one for the service control manager too: it restarts the service
    let exit = result.is_err().then_some(1);
    *RESULT.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
    set_status(SERVICE_STOPPED, exit, 0);
}

unsafe extern "system" fn handler(control: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_PRESHUTDOWN | SERVICE_CONTROL_SHUTDOWN => {
            set_status(SERVICE_STOP_PENDING, None, STOP_SECS * 1000);
            crate::session::end();
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => ERROR_CALL_NOT_IMPLEMENTED,
    }
}

/// A handle of the service control manager, closed when dropped.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle this program opened
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager(access: u32) -> Result<Handle, String> {
    // SAFETY: the local computer's database
    let h = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), access) };
    if h.is_null() { Err(denied(last_error())) } else { Ok(Handle(h)) }
}

fn denied(e: io::Error) -> String {
    if is(&e, ERROR_ACCESS_DENIED) {
        "the system service needs administrator rights (an elevated prompt)".into()
    } else {
        format!("service control manager: {e}")
    }
}

/// The service, or None if there is none.
fn open(scm: &Handle, access: u32) -> Result<Option<Handle>, String> {
    open_named(scm, WINDOWS_NAME, access)
}

/// The service `name`, or None if there is none.
fn open_named(scm: &Handle, name: &str, access: u32) -> Result<Option<Handle>, String> {
    let name = wide(name);
    // SAFETY: an open manager and a NUL-terminated name
    let h = unsafe { OpenServiceW(scm.0, name.as_ptr(), access) };
    if !h.is_null() {
        return Ok(Some(Handle(h)));
    }
    let e = last_error();
    if is(&e, ERROR_SERVICE_DOES_NOT_EXIST) { Ok(None) } else { Err(denied(e)) }
}

fn query(service: &Handle) -> Result<SERVICE_STATUS, String> {
    // SAFETY: an all-integer struct
    let mut s: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: an open service and a live status
    if unsafe { QueryServiceStatus(service.0, &mut s) } == 0 {
        return Err(format!("{WINDOWS_NAME}: {}", last_error()));
    }
    Ok(s)
}

/// Waits until the service is in `state` (or no longer pending), at most `limit`.
fn wait_for(service: &Handle, state: u32, limit: Duration) -> Result<u32, String> {
    let start = Instant::now();
    loop {
        let now = query(service)?.dwCurrentState;
        let pending = now == SERVICE_START_PENDING || now == SERVICE_STOP_PENDING;
        if now == state || !pending || start.elapsed() > limit {
            return Ok(now);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn state_word(state: u32) -> &'static str {
    match state {
        SERVICE_RUNNING => "running",
        SERVICE_STOPPED => "stopped",
        SERVICE_START_PENDING => "starting",
        SERVICE_STOP_PENDING => "stopping",
        _ => "in another state",
    }
}

pub fn manage(what: Manage, setup: &Setup) -> Result<String, String> {
    match (setup.scope, what) {
        (Scope::System, Manage::Install) => install(setup),
        (Scope::System, Manage::Uninstall) => uninstall(),
        (Scope::System, Manage::Status) => status(),
        (Scope::User, Manage::Install) => install_task(setup),
        (Scope::User, Manage::Uninstall) => match schtasks(&["/Delete", "/TN", TASK_NAME, "/F"]) {
            Ok(_) => Ok(format!(
                "task \"{TASK_NAME}\" removed; a core it started runs until it is ended"
            )),
            Err(_) if task_status().is_none() => Ok(format!("no task \"{TASK_NAME}\"")),
            Err(e) => Err(e),
        },
        (Scope::User, Manage::Status) => {
            Ok(task_status().unwrap_or_else(|| format!("no task \"{TASK_NAME}\"")))
        }
    }
}

/// Err: others than the administrators may change `program`, the library it runs or their
/// folder; the services' accounts run them (CC-10).
fn only_admins_change(program: &Path) -> Result<(), String> {
    let run = parts(program);
    run.iter().try_for_each(|p| super::acl::only_admins_write(p, &[])).map_err(|e| {
        format!("{e}: the system service runs only a program that only the administrators may change (installed by the setup, or copied to Program Files)")
    })
}

/// What a service of `program` runs, and the folder: who may change that puts files beside it.
fn parts(program: &Path) -> Vec<PathBuf> {
    let folder = program.parent().unwrap_or(program);
    // (`paxon_base::shared::LIBRARY`, which is there only with that feature)
    let library = folder.join("paxon_nt.dll");
    let mut parts = vec![program.to_path_buf(), folder.to_path_buf()];
    // (a program built whole has none)
    parts.extend(library.exists().then_some(library));
    parts
}

/// The services after an update by the setup: that of the update helper, and the core's with
/// the program of now, as the setup may have gone to another folder. A helper is not left where
/// others than the administrators may change the program it runs as the system.
pub fn update_services() -> Result<(), String> {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Err(e) = only_admins_change(&program) {
        let _ = uninstall_helper();
        return Err(e);
    }
    install_helper()?;
    let scm = manager(SC_MANAGER_CONNECT)?;
    let access = SERVICE_QUERY_CONFIG | SERVICE_CHANGE_CONFIG;
    let Some(service) = open(&scm, access)? else { return Ok(()) };
    let line = command_line(&service)?;
    let new = with_program(&line, &program.to_string_lossy());
    if new.eq_ignore_ascii_case(&line) {
        return Ok(());
    }
    let new = wide(&new);
    // SAFETY: an open service and a NUL-terminated string; the null ones leave all else as it is
    let changed = unsafe {
        ChangeServiceConfigW(
            service.0,
            SERVICE_NO_CHANGE,
            SERVICE_NO_CHANGE,
            SERVICE_NO_CHANGE,
            new.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if changed == 0 { Err(format!("{WINDOWS_NAME}: {}", last_error())) } else { Ok(()) }
}

/// The command line `service` is started with.
fn command_line(service: &Handle) -> Result<String, String> {
    // (the most the call returns; aligned as the structure at its beginning)
    let mut buffer = vec![0u64; 1024];
    let size = (buffer.len() * 8) as u32;
    let config = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    let mut needed = 0;
    // SAFETY: an open service and a buffer of `size` bytes
    if unsafe { QueryServiceConfigW(service.0, config, size, &mut needed) } == 0 {
        return Err(format!("{WINDOWS_NAME}: {}", last_error()));
    }
    // SAFETY: filled by the call: a NUL-terminated string in the buffer, which lives on
    let line = unsafe {
        let p = (*config).lpBinaryPathName;
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        std::slice::from_raw_parts(p, len)
    };
    Ok(String::from_utf16_lossy(line))
}

/// The command line `line` with `program` in place of its program, the arguments as they are.
fn with_program(line: &str, program: &str) -> String {
    let args = match line.strip_prefix('"') {
        Some(l) => l.split_once('"').map_or("", |(_, args)| args),
        None => line.find(' ').map_or("", |i| &line[i..]),
    };
    super::quote_windows(program) + args
}

#[cfg(test)]
#[test]
fn an_update_to_another_folder_keeps_the_arguments() {
    let new = r"D:\Funk\paxon-core.exe";
    let line = r#""C:\Program Files\Paxon\paxon-core.exe" --service --config "C:\ProgramData\Paxon NT\paxon.toml" --listen 0.0.0.0:7040"#;
    assert_eq!(
        with_program(line, new),
        r#"D:\Funk\paxon-core.exe --service --config "C:\ProgramData\Paxon NT\paxon.toml" --listen 0.0.0.0:7040"#
    );
    assert_eq!(with_program(line, r"C:\Program Files\Paxon\paxon-core.exe"), line);
    assert_eq!(with_program(r"C:\P\paxon-core.exe --service", new), format!("{new} --service"));
    assert_eq!(with_program(r"C:\P\paxon-core.exe", new), new);
}

/// The library holds the code the services run: it counts as the program does.
#[cfg(test)]
#[test]
fn others_may_not_change_what_a_service_runs() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("paxon-core.exe");
    std::fs::write(&program, "").unwrap();
    assert_eq!(parts(&program), [program.clone(), dir.path().into()]);
    let library = dir.path().join("paxon_nt.dll");
    std::fs::write(&library, "").unwrap();
    assert_eq!(parts(&program), [program.clone(), dir.path().into(), library]);
    assert!(only_admins_change(&program).is_err(), "a folder of the user's");
    // a program of the system in its folder, as one the setup has installed
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    only_admins_change(&Path::new(&root).join(r"System32\sc.exe")).unwrap();
}

fn install(setup: &Setup) -> Result<String, String> {
    let scm = manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    only_admins_change(&program)?;
    let data = system_data();
    // a folder there before, which a user may have made and filled (CC-11): only one of the
    // administrators, which only they and the service change
    if data.exists() {
        super::acl::only_admins_write(&data, &[super::acl::LOCAL_SERVICE]).map_err(|e| {
            format!("{e}: check its files, remove the folder, and set up the service again")
        })?;
    }
    super::can_take_data()?;
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    secure(&data)?;
    let line = wide(&setup.windows_command_line());
    let display = wide(DISPLAY_NAME);
    let account = wide(ACCOUNT);
    let name = wide(WINDOWS_NAME);
    // SAFETY: an open manager and NUL-terminated strings
    let created = unsafe {
        CreateServiceW(
            scm.0,
            name.as_ptr(),
            display.as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_WIN32_OWN_PROCESS,
            SERVICE_AUTO_START,
            SERVICE_ERROR_NORMAL,
            line.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            account.as_ptr(),
            std::ptr::null(),
        )
    };
    let service = if created.is_null() {
        let e = last_error();
        if !is(&e, ERROR_SERVICE_EXISTS) {
            return Err(denied(e));
        }
        // set up again: the program and its options as now
        let service = open(&scm, SERVICE_ALL_ACCESS)?.ok_or("the service went away")?;
        // SAFETY: an open service and NUL-terminated strings
        let changed = unsafe {
            ChangeServiceConfigW(
                service.0,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                line.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null(),
                account.as_ptr(),
                std::ptr::null(),
                display.as_ptr(),
            )
        };
        if changed == 0 {
            return Err(denied(last_error()));
        }
        service
    } else {
        Handle(created)
    };
    configure(&service)?;
    register_event_source()?;
    // the update helper installs the setup: only for a program the setup installed (CC-10)
    if matches!(update::install(), Some(update::Install::WindowsSetup)) {
        install_helper()?;
    } else {
        uninstall_helper()?;
    }
    // (one that runs already is to run with the program and the options of now)
    let state = stop_and_wait(&service)?;
    if state != SERVICE_STOPPED {
        return Err(format!("{WINDOWS_NAME} does not stop: it is still {}", state_word(state)));
    }
    // (the files take the folder's rights)
    let taken = super::take_data(None)?;
    let state = start_and_wait(&service)
        .map_err(|e| format!("the service was set up but did not start: {e}"))?;
    let log = data.join(paxon_base::log::CORE_FILE);
    if state == SERVICE_RUNNING {
        Ok(format!(
            "{taken}service {WINDOWS_NAME} (\"{DISPLAY_NAME}\") runs; its settings: {}",
            setup.settings().unwrap_or_default().display()
        ))
    } else {
        Err(format!(
            "service {WINDOWS_NAME} was set up but is {}; see {}",
            state_word(state),
            log.display()
        ))
    }
}

/// Description, delayed automatic start, restart after failures (also after an end with an
/// error), time to keep the links at the shutdown.
fn configure(service: &Handle) -> Result<(), String> {
    let mut description = wide(DESCRIPTION);
    let d = SERVICE_DESCRIPTIONW { lpDescription: description.as_mut_ptr() };
    let delayed = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: 1 };
    let (first, later) = RESTART_SECS;
    let mut actions = [
        SC_ACTION { Type: SC_ACTION_RESTART, Delay: first * 1000 },
        SC_ACTION { Type: SC_ACTION_RESTART, Delay: later * 1000 },
        SC_ACTION { Type: SC_ACTION_RESTART, Delay: later * 1000 },
    ];
    let failure = SERVICE_FAILURE_ACTIONSW {
        // the count of failures begins anew after a day
        dwResetPeriod: 86_400,
        lpRebootMsg: std::ptr::null_mut(),
        lpCommand: std::ptr::null_mut(),
        cActions: 3,
        lpsaActions: actions.as_mut_ptr(),
    };
    let flag = SERVICE_FAILURE_ACTIONS_FLAG { fFailureActionsOnNonCrashFailures: 1 };
    let preshutdown = SERVICE_PRESHUTDOWN_INFO { dwPreshutdownTimeout: STOP_SECS * 1000 };
    let infos: [(u32, *const c_void); 5] = [
        (SERVICE_CONFIG_DESCRIPTION, (&raw const d).cast()),
        (SERVICE_CONFIG_DELAYED_AUTO_START_INFO, (&raw const delayed).cast()),
        (SERVICE_CONFIG_FAILURE_ACTIONS, (&raw const failure).cast()),
        (SERVICE_CONFIG_FAILURE_ACTIONS_FLAG, (&raw const flag).cast()),
        (SERVICE_CONFIG_PRESHUTDOWN_INFO, (&raw const preshutdown).cast()),
    ];
    for (level, info) in infos {
        // SAFETY: an open service and the structure that belongs to the level, alive here
        if unsafe { ChangeServiceConfig2W(service.0, level, info) } == 0 {
            return Err(format!("service configuration {level}: {}", last_error()));
        }
    }
    Ok(())
}

/// The service's source in the application log (K-10, `paxon_base::log::system`).
const EVENT_SOURCE_KEY: &str =
    r"HKLM\SYSTEM\CurrentControlSet\Services\EventLog\Application\PaxonCore";

/// Registers the event source, whose texts come from `EventCreate.exe` (its messages are only
/// the text of the entry): the event viewer shows the service's entries as written.
fn register_event_source() -> Result<(), String> {
    let reg = system_tool("reg.exe");
    let file = r"%SystemRoot%\System32\EventCreate.exe";
    let message = [
        "add",
        EVENT_SOURCE_KEY,
        "/v",
        "EventMessageFile",
        "/t",
        "REG_EXPAND_SZ",
        "/d",
        file,
        "/f",
    ];
    command(&reg, &message)?;
    // error, warning, information
    let types =
        ["add", EVENT_SOURCE_KEY, "/v", "TypesSupported", "/t", "REG_DWORD", "/d", "7", "/f"];
    command(&reg, &types).map(|_| ())
}

/// The data folder of the system service: the system and the administrators may do
/// everything, the service (LocalService) change, the user at the screen read (the lock file
/// with the local clients' key); no one else.
fn secure(data: &std::path::Path) -> Result<(), String> {
    let icacls = system_tool("icacls.exe");
    let dir = data.to_string_lossy();
    let mut args = vec![
        dir.as_ref(),
        "/inheritance:r",
        "/grant:r",
        "*S-1-5-18:(OI)(CI)F",
        "*S-1-5-32-544:(OI)(CI)F",
        "*S-1-5-19:(OI)(CI)M",
    ];
    let user = this_user();
    let grant = user.as_ref().map(|u| format!("{u}:(OI)(CI)RX"));
    if let Some(g) = &grant {
        args.push(g);
    }
    args.push("/Q");
    command(&icacls, &args).map(|_| ())
}

/// `DOMAIN\name` of the user at the screen of this program's session: elevated with another
/// administrator's password, the program runs as that one, but the window to be let in is
/// the user's (CC-36). Without a user of the session (a remote shell), the one running this.
fn this_user() -> Option<String> {
    session_user().or_else(|| {
        let name = std::env::var("USERNAME").ok()?;
        Some(match std::env::var("USERDOMAIN") {
            Ok(d) if !d.is_empty() => format!(r"{d}\{name}"),
            _ => name,
        })
    })
}

/// `DOMAIN\name` of the user logged on to this process's session.
fn session_user() -> Option<String> {
    use windows_sys::Win32::System::RemoteDesktop::{
        ProcessIdToSessionId, WTS_CURRENT_SERVER_HANDLE, WTS_INFO_CLASS, WTSDomainName,
        WTSFreeMemory, WTSQuerySessionInformationW, WTSUserName,
    };
    let mut session = 0u32;
    // SAFETY: this process and a live u32
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 {
        return None;
    }
    let query = |class: WTS_INFO_CLASS| -> Option<String> {
        let mut buffer: windows_sys::core::PWSTR = std::ptr::null_mut();
        let mut bytes = 0u32;
        // SAFETY: the local server, a session and live out-pointers; freed below
        let ok = unsafe {
            WTSQuerySessionInformationW(
                WTS_CURRENT_SERVER_HANDLE,
                session,
                class,
                &mut buffer,
                &mut bytes,
            )
        };
        if ok == 0 || buffer.is_null() {
            return None;
        }
        // SAFETY: the call's buffer of `bytes` bytes, UTF-16 with its end
        let units = unsafe { std::slice::from_raw_parts(buffer, bytes as usize / 2) };
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        let text = String::from_utf16_lossy(&units[..end]);
        // SAFETY: the buffer of the call, freed once
        unsafe { WTSFreeMemory(buffer.cast()) };
        Some(text)
    };
    let name = query(WTSUserName).filter(|n| !n.is_empty())?;
    Some(match query(WTSDomainName) {
        Some(d) if !d.is_empty() => format!(r"{d}\{name}"),
        _ => name,
    })
}

/// The user of the session is told as `DOMAIN\name` (or a name alone), where there is one.
#[cfg(test)]
#[test]
fn the_user_of_the_session() {
    if let Some(u) = session_user() {
        assert!(!u.is_empty() && !u.ends_with('\\') && !u.contains('\0'), "{u:?}");
    }
    assert!(this_user().is_some());
}

/// A program of System32, not one found in the PATH.
fn system_tool(name: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\{name}")
}

/// Starts the service and waits for it; its state then.
fn start_and_wait(service: &Handle) -> Result<u32, String> {
    // SAFETY: an open service, no arguments
    if unsafe { StartServiceW(service.0, 0, std::ptr::null()) } == 0 {
        let e = last_error();
        if !is(&e, ERROR_SERVICE_ALREADY_RUNNING) {
            return Err(e.to_string());
        }
    }
    wait_for(service, SERVICE_RUNNING, Duration::from_secs(30))
}

/// Stops the service and waits for its end; its state then.
fn stop_and_wait(service: &Handle) -> Result<u32, String> {
    // SAFETY: an all-integer struct
    let mut s: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: an open service and a live status
    if unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut s) } == 0 {
        let e = last_error();
        if !is(&e, ERROR_SERVICE_NOT_ACTIVE) {
            return Err(format!("{WINDOWS_NAME} does not stop: {e}"));
        }
    }
    wait_for(service, SERVICE_STOPPED, Duration::from_secs(u64::from(STOP_SECS) + 5))
}

/// Whether this program has the rights to change the service.
pub fn may_change() -> Result<(), String> {
    manager(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE).map(|_| ())
}

/// Stops the system service if it runs; whether it did.
pub fn stop(scope: Scope) -> Result<bool, String> {
    if scope == Scope::User {
        return Ok(false);
    }
    let scm = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&scm, SERVICE_STOP | SERVICE_QUERY_STATUS)? else {
        return Ok(false);
    };
    if query(&service)?.dwCurrentState == SERVICE_STOPPED {
        return Ok(false);
    }
    match stop_and_wait(&service)? {
        SERVICE_STOPPED => Ok(true),
        state => Err(format!("{WINDOWS_NAME} does not stop: it is still {}", state_word(state))),
    }
}

/// Starts the system service or the user's task.
pub fn start(scope: Scope) -> Result<(), String> {
    if scope == Scope::User {
        return run_task();
    }
    let scm = manager(SC_MANAGER_CONNECT)?;
    let service = open(&scm, SERVICE_START | SERVICE_QUERY_STATUS)?
        .ok_or_else(|| format!("no service {WINDOWS_NAME}"))?;
    match start_and_wait(&service)? {
        SERVICE_RUNNING => Ok(()),
        state => Err(format!("{WINDOWS_NAME} is {}", state_word(state))),
    }
}

fn uninstall() -> Result<String, String> {
    let scm = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&scm, SERVICE_STOP | SERVICE_QUERY_STATUS | DELETE)? else {
        return Ok(format!("no service {WINDOWS_NAME}"));
    };
    let state = stop_and_wait(&service)?;
    // SAFETY: an open service
    if unsafe { DeleteService(service.0) } == 0 {
        return Err(format!("{WINDOWS_NAME}: {}", last_error()));
    }
    uninstall_helper()?;
    let _ = command(&system_tool("reg.exe"), &["delete", EVENT_SOURCE_KEY, "/f"]);
    Ok(if state == SERVICE_STOPPED {
        format!("service {WINDOWS_NAME} stopped and removed")
    } else {
        format!("service {WINDOWS_NAME} removed; it is still {}", state_word(state))
    })
}

fn status() -> Result<String, String> {
    let scm = manager(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&scm, SERVICE_QUERY_STATUS)? else {
        return Ok(format!("no service {WINDOWS_NAME}"));
    };
    let s = query(&service)?;
    Ok(format!("service {WINDOWS_NAME} (\"{DISPLAY_NAME}\") is {}", state_word(s.dwCurrentState)))
}

/// Whether the service (system) or the logon task (user) is there.
pub fn installed(scope: Scope) -> bool {
    match scope {
        Scope::System => manager(SC_MANAGER_CONNECT)
            .and_then(|scm| open(&scm, SERVICE_QUERY_STATUS))
            .is_ok_and(|s| s.is_some()),
        Scope::User => schtasks(&["/Query", "/TN", TASK_NAME]).is_ok(),
    }
}

fn schtasks(args: &[&str]) -> Result<String, String> {
    command(&system_tool("schtasks.exe"), args)
}

/// The task's state as `schtasks` tells it; None without the task.
fn task_status() -> Option<String> {
    schtasks(&["/Query", "/TN", TASK_NAME, "/FO", "LIST"]).ok().map(|t| t.trim().to_string())
}

/// Starts the core of the user's task now.
pub fn run_task() -> Result<(), String> {
    schtasks(&["/Run", "/TN", TASK_NAME]).map(|_| ())
}

fn install_task(setup: &Setup) -> Result<String, String> {
    let user = this_user().ok_or("no user name (USERNAME)")?;
    let xml = setup.windows_task_xml(&user);
    // the task scheduler reads UTF-16 with a byte order mark
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    let file = std::env::temp_dir().join(format!("paxon-core-task-{}.xml", std::process::id()));
    std::fs::write(&file, bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    let f = file.to_string_lossy().into_owned();
    let created = schtasks(&["/Create", "/TN", TASK_NAME, "/XML", &f, "/F"]);
    let _ = std::fs::remove_file(&file);
    created?;
    run_task()?;
    Ok(format!("task \"{TASK_NAME}\" set up: the core starts at each logon of {user}, now too"))
}
