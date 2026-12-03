//! Windows process and disk helpers for the installer.

use easyue_core::model::normalize_path;
use std::path::{Path, PathBuf};

/// True when an Unreal Editor runs from inside `engine`.
pub fn editor_running_under(exe_paths: &[PathBuf], engine: &Path) -> bool {
    let root = format!("{}\\", normalize_path(engine));
    exe_paths.iter().any(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        (name == "unrealeditor.exe" || name == "unrealeditor-cmd.exe") && normalize_path(p).starts_with(&root)
    })
}

/// Full exe paths of running processes we may query (others are skipped).
#[cfg(windows)]
pub fn running_exe_paths() -> Vec<PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                let mut buf = [0u16; 1024];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                    out.push(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])));
                }
                let _ = CloseHandle(h);
            }
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

#[cfg(not(windows))]
pub fn running_exe_paths() -> Vec<PathBuf> {
    Vec::new()
}

/// Free bytes for the current user on the drive holding `path`.
#[cfg(windows)]
pub fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None).ok()? };
    Some(free)
}

#[cfg(not(windows))]
pub fn free_bytes(_path: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_under_engine_is_detected() {
        let p = vec![PathBuf::from(r"F:\UE_5.8\Engine\Binaries\Win64\UnrealEditor.exe")];
        assert!(editor_running_under(&p, Path::new(r"f:\ue_5.8")));
        assert!(editor_running_under(&p, Path::new(r"F:\UE_5.8\")));
        assert!(!editor_running_under(&p, Path::new(r"F:\UE_5.8x")));
        assert!(editor_running_under(&[PathBuf::from(r"F:\UE_5.8\Engine\Binaries\Win64\unrealeditor-cmd.EXE")], Path::new(r"F:\UE_5.8")));
        assert!(!editor_running_under(&[PathBuf::from(r"F:\UE_5.8\Engine\Binaries\Win64\CrashReportClient.exe")], Path::new(r"F:\UE_5.8")));
    }

    #[test]
    fn free_bytes_reads_system_drive() {
        assert!(free_bytes(Path::new("C:\\")).unwrap() > 0);
    }

    #[test]
    fn running_exe_paths_include_this_test() {
        let me = std::env::current_exe().unwrap();
        let names: Vec<_> = running_exe_paths().iter().filter_map(|p| p.file_name().map(|n| n.to_owned())).collect();
        assert!(names.contains(&me.file_name().unwrap().to_owned()));
    }
}
