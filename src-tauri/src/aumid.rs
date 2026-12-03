//! Registers EasyUE's notification identity (AppUserModelID) under HKCU so
//! Windows shows toasts from the uninstalled exe as "EasyUE" (F2 spec 6.8.1).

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
