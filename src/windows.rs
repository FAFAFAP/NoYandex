use crate::cleanup::{is_yandex_browser_path, Options};
use std::env;
use std::ffi::c_void;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::ptr;

type Handle = *mut c_void;

const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const PROCESS_TERMINATE: u32 = 0x0001;
const MAX_PATH: usize = 260;

#[repr(C)]
struct ProcessEntry32W {
    size: u32,
    usage: u32,
    process_id: u32,
    default_heap_id: usize,
    module_id: u32,
    threads: u32,
    parent_process_id: u32,
    priority_class_base: i32,
    flags: u32,
    executable: [u16; MAX_PATH],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
    fn Process32FirstW(snapshot: Handle, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: Handle, entry: *mut ProcessEntry32W) -> i32;
    fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> Handle;
    fn QueryFullProcessImageNameW(
        process: Handle,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
    fn TerminateProcess(process: Handle, exit_code: u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(
        window: *mut c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show_command: i32,
    ) -> *mut c_void;
}

const REGISTRY_KEYS: &[&str] = &[
    r"HKCU\Software\Yandex\YandexBrowser",
    r"HKCU\Software\Yandex\Yandex Browser",
    r"HKLM\SOFTWARE\Yandex\YandexBrowser",
    r"HKLM\SOFTWARE\Yandex\Yandex Browser",
    r"HKLM\SOFTWARE\WOW6432Node\Yandex\YandexBrowser",
    r"HKLM\SOFTWARE\WOW6432Node\Yandex\Yandex Browser",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Yandex Browser",
    r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser",
    r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Yandex Browser",
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\YandexBrowser",
    r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Yandex Browser",
];

enum Elevation {
    AlreadyAdmin,
    Launched,
}

pub fn run(options: Options) -> i32 {
    println!("NoYandex v2.0 - Yandex Browser uninstaller");

    if options.dry_run {
        println!("Dry run: no changes will be made.");
    } else {
        if !options.yes && !confirm() {
            println!("Cancelled.");
            return 0;
        }

        match ensure_admin() {
            Ok(Elevation::AlreadyAdmin) => {}
            Ok(Elevation::Launched) => {
                println!("Relaunched with administrator rights.");
                return 0;
            }
            Err(error) => {
                eprintln!("error: {error}");
                return 1;
            }
        }
    }

    let mut errors = Vec::new();
    record(terminate_browser_processes(options.dry_run), &mut errors);
    record(remove_browser_directories(options.dry_run), &mut errors);
    record(clean_registry(options.dry_run), &mut errors);
    record(remove_shortcuts(options.dry_run), &mut errors);

    if errors.is_empty() {
        if options.dry_run {
            println!("Dry run complete. No changes were made.");
        } else {
            println!("Yandex Browser removal finished.");
        }
        0
    } else {
        eprintln!("Finished with {} error(s).", errors.len());
        1
    }
}

fn confirm() -> bool {
    print!("Remove Yandex Browser files, registry entries, and shortcuts? [y/N] ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "д" | "да"
    )
}

fn ensure_admin() -> Result<Elevation, String> {
    if unsafe { IsUserAnAdmin() } != 0 {
        return Ok(Elevation::AlreadyAdmin);
    }

    let executable = env::current_exe()
        .map_err(|error| format!("could not locate the current executable: {error}"))?;
    let file = wide_path(&executable);
    let operation = wide("runas");
    let parameters = wide("--yes");
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            ptr::null(),
            1,
        )
    };

    if result as isize <= 32 {
        Err(format!(
            "could not request administrator rights: {}",
            io::Error::last_os_error()
        ))
    } else {
        Ok(Elevation::Launched)
    }
}

fn terminate_browser_processes(dry_run: bool) -> Result<(), String> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot as isize == -1 {
        return Err(format!(
            "could not enumerate processes: {}",
            io::Error::last_os_error()
        ));
    }

    let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
    entry.size = std::mem::size_of::<ProcessEntry32W>() as u32;
    let mut first_error = None;

    if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
        loop {
            let process_id = entry.process_id;
            if process_id != std::process::id() {
                if let Some(path) = process_image_path(process_id) {
                    if is_yandex_browser_path(&path) {
                        if dry_run {
                            println!("[dry-run] Would terminate {path} (PID {process_id})");
                        } else {
                            println!("Terminating {path} (PID {process_id})");
                            let process = unsafe { OpenProcess(PROCESS_TERMINATE, 0, process_id) };
                            if process.is_null() {
                                set_error(
                                    &mut first_error,
                                    format!(
                                        "could not open process {process_id}: {}",
                                        io::Error::last_os_error()
                                    ),
                                );
                            } else {
                                let terminated = unsafe { TerminateProcess(process, 1) };
                                unsafe {
                                    CloseHandle(process);
                                }
                                if terminated == 0 {
                                    set_error(
                                        &mut first_error,
                                        format!(
                                            "could not terminate process {process_id}: {}",
                                            io::Error::last_os_error()
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
            }

            if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                break;
            }
        }
    } else {
        set_error(
            &mut first_error,
            format!(
                "could not read the process list: {}",
                io::Error::last_os_error()
            ),
        );
    }

    unsafe {
        CloseHandle(snapshot);
    }

    first_error.map_or(Ok(()), Err)
}

fn process_image_path(process_id: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if process.is_null() {
        return None;
    }

    let mut buffer = [0u16; 32_768];
    let mut size = buffer.len() as u32;
    let result = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size) };
    unsafe {
        CloseHandle(process);
    }

    if result == 0 {
        return None;
    }

    let length = (size as usize).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

fn browser_directories() -> Vec<PathBuf> {
    let mut directories = Vec::new();
    for variable in [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "LOCALAPPDATA",
        "APPDATA",
    ] {
        if let Some(root) = env::var_os(variable) {
            let root = PathBuf::from(root);
            directories.push(root.join("Yandex").join("Yandex Browser"));
            directories.push(root.join("Yandex").join("YandexBrowser"));
        }
    }
    directories.sort();
    directories.dedup();
    directories
}

fn remove_browser_directories(dry_run: bool) -> Result<(), String> {
    let mut first_error = None;
    for directory in browser_directories() {
        if dry_run {
            println!("[dry-run] Would remove directory: {}", directory.display());
            continue;
        }
        if !directory.exists() {
            continue;
        }

        println!("Removing directory: {}", directory.display());
        if let Err(error) = fs::remove_dir_all(&directory) {
            set_error(
                &mut first_error,
                format!("could not remove {}: {error}", directory.display()),
            );
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn shortcut_files() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(profile) = env::var_os("USERPROFILE") {
        roots.push(PathBuf::from(profile).join("Desktop"));
    }
    if let Some(public) = env::var_os("PUBLIC") {
        roots.push(PathBuf::from(public).join("Desktop"));
    }
    if let Some(program_data) = env::var_os("PROGRAMDATA") {
        roots.push(
            PathBuf::from(program_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(app_data) = env::var_os("APPDATA") {
        roots.push(
            PathBuf::from(app_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    let mut files = Vec::new();
    for root in roots {
        files.push(root.join("Yandex Browser.lnk"));
        files.push(root.join("Yandex.lnk"));
    }
    files.sort();
    files.dedup();
    files
}

fn remove_shortcuts(dry_run: bool) -> Result<(), String> {
    let mut first_error = None;
    for shortcut in shortcut_files() {
        if dry_run {
            println!("[dry-run] Would remove shortcut: {}", shortcut.display());
            continue;
        }
        if !shortcut.exists() {
            continue;
        }

        println!("Removing shortcut: {}", shortcut.display());
        if let Err(error) = fs::remove_file(&shortcut) {
            set_error(
                &mut first_error,
                format!("could not remove {}: {error}", shortcut.display()),
            );
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn clean_registry(dry_run: bool) -> Result<(), String> {
    let mut first_error = None;
    for key in REGISTRY_KEYS {
        if dry_run {
            println!("[dry-run] Would delete registry key: {key}");
            continue;
        }

        match Command::new("reg").arg("query").arg(key).output() {
            Ok(output) if output.status.success() => {
                println!("Deleting registry key: {key}");
                match Command::new("reg")
                    .arg("delete")
                    .arg(key)
                    .arg("/f")
                    .output()
                {
                    Ok(output) if output.status.success() => {}
                    Ok(output) => set_error(
                        &mut first_error,
                        format!("could not delete {key}: {}", command_output(&output)),
                    ),
                    Err(error) => set_error(
                        &mut first_error,
                        format!("could not run reg delete for {key}: {error}"),
                    ),
                }
            }
            Ok(_) => {}
            Err(error) => set_error(
                &mut first_error,
                format!("could not run reg query for {key}: {error}"),
            ),
        }
    }
    first_error.map_or(Ok(()), Err)
}

fn command_output(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("{stdout}{stderr}").trim().to_string()
}

fn record(result: Result<(), String>, errors: &mut Vec<String>) {
    if let Err(error) = result {
        eprintln!("warning: {error}");
        errors.push(error);
    }
}

fn set_error(slot: &mut Option<String>, message: String) {
    if slot.is_none() {
        *slot = Some(message);
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    wide(&path.to_string_lossy())
}
