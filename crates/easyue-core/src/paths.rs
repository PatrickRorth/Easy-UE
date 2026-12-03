use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct EpicPaths {
    pub launcher_installed: PathBuf,
    pub manifests_dir: PathBuf,
    pub ue_local_app_data: PathBuf,
}

impl EpicPaths {
    pub fn system() -> Self {
        let local = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("C:\\"));
        Self {
            launcher_installed: PathBuf::from(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat"),
            manifests_dir: PathBuf::from(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests"),
            ue_local_app_data: local.join("UnrealEngine"),
        }
    }
}
