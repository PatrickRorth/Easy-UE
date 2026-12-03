//! EasyUE's notification identity (AppUserModelID). Windows only shows toasts
//! from an uninstalled exe when a Start-menu shortcut carries the AUMID (live
//! test 2026-12-03: the HKCU key alone was not enough). We write both.

pub const AUMID: &str = "dk.easyue.launcher";

#[cfg(windows)]
pub fn register() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{AUMID}")) else {
        return;
    };
    let _ = key.set_value("DisplayName", &"EasyUE");
    if let Some(icon) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("icon.png"))).filter(|p| p.exists()) {
        let _ = key.set_value("IconUri", &icon.to_string_lossy().to_string());
    }
}

#[cfg(not(windows))]
pub fn register() {}

/// `Start-menu\Programmer\EasyUE.lnk` pointing at this exe, with the AUMID.
#[cfg(windows)]
pub fn ensure_shortcut() {
    use windows::Win32::UI::Shell::{FOLDERID_Programs, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    let Ok(exe) = std::env::current_exe() else { return };
    let programs = unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
                s
            }
            Err(_) => return,
        }
    };
    if programs.is_empty() {
        return;
    }
    let _ = write_shortcut(&std::path::Path::new(&programs).join("EasyUE.lnk"), &exe, AUMID);
}

#[cfg(not(windows))]
pub fn ensure_shortcut() {}

#[cfg(windows)]
fn com_init() {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    // S_FALSE / RPC_E_CHANGED_MODE just mean COM is already initialised here.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

#[cfg(windows)]
pub fn write_shortcut(lnk: &std::path::Path, target: &std::path::Path, aumid: &str) -> windows::core::Result<()> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    com_init();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.SetDescription(&HSTRING::from("EasyUE"))?;
        let store: IPropertyStore = link.cast()?;
        // VT_BSTR; the shell accepts it (verified by shortcut_carries_aumid).
        let value = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(aumid);
        store.SetValue(&PKEY_AppUserModel_ID, &value)?;
        store.Commit()?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true)
    }
}

#[cfg(all(windows, test))]
pub fn read_shortcut_aumid(lnk: &std::path::Path) -> Option<String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    com_init();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ).ok()?;
        let store: IPropertyStore = link.cast().ok()?;
        let v = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        Some(v.to_string())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn shortcut_carries_aumid() {
        let dir = tempfile::tempdir().unwrap();
        let lnk = dir.path().join("EasyUE.lnk");
        let target = std::env::current_exe().unwrap();
        write_shortcut(&lnk, &target, AUMID).unwrap();
        assert_eq!(read_shortcut_aumid(&lnk).as_deref(), Some(AUMID));
    }
}
