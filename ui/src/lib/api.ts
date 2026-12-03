import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl as openerOpenUrl } from "@tauri-apps/plugin-opener";
import { open } from "@tauri-apps/plugin-dialog";

export type EngineSource = "Launcher" | "Registry";
export type InstallTarget = "Engine" | "Project";
export type ProjectSource = "Recent" | "Folder";

export interface Engine {
  id: string;
  version: string;
  path: string;
  editorExe: string | null;
  source: EngineSource;
}

export interface Plugin {
  folderName: string;
  displayName: string;
  versionName: string | null;
  appVersion: string | null;
  catalogItemId: string | null;
  isFab: boolean;
  thumbnailUrl: string | null;
  createdBy: string | null;
  path: string;
  target: InstallTarget;
  /** EasyUE installed or updated it and can undo. */
  canUndo: boolean;
}

export interface ProjectView {
  name: string;
  uprojectPath: string;
  engineAssociation: string;
  lastOpened: string | null;
  source: ProjectSource;
  engineVersion: string | null;
  editorExe: string | null;
}

export interface Settings {
  projectFolders: string[];
}

export interface AuthStatus {
  loggedIn: boolean;
  displayName: string | null;
  /** A stored login exists but Epic could not be reached; retried every 15 min. */
  offline: boolean;
}

export interface UpdateInfo {
  title: string;
  enginePath: string;
  artifactId: string;
  assetId: string;
  namespace: string;
  installedCl: number;
  latestCl: number;
  latestBuild: string;
  /** False when only matched by legacy item id: open Fab instead. */
  installable: boolean;
  fabUrl: string;
}

export interface EngineUpdate {
  appName: string;
  enginePath: string;
  installedVersion: string;
  latestVersion: string;
  installedCl: number;
  latestCl: number;
}

export interface NewEngine {
  appName: string;
  version: string;
}

export interface LibraryItem {
  assetId: string;
  title: string;
  url: string;
}

export interface CheckView {
  plugins: UpdateInfo[];
  engines: EngineUpdate[];
  newEngines: NewEngine[];
  newPurchases: LibraryItem[];
}

export type CheckStatus = { kind: "idle" } | { kind: "running" } | { kind: "failed"; message: string; at: string };

export interface CheckStateView {
  lastGood: CheckView | null;
  status: CheckStatus;
  lastSuccess: string | null;
}

export const listEngines = () => invoke<Engine[]>("list_engines");
export const listPlugins = (enginePath: string) => invoke<Plugin[]>("list_plugins", { enginePath });
export const listProjects = () => invoke<ProjectView[]>("list_projects");
export const launchProject = (uprojectPath: string) => invoke<void>("launch_project", { uprojectPath });
export const getSettings = () => invoke<Settings>("get_settings");
export const addProjectFolder = (path: string) => invoke<Settings>("add_project_folder", { path });
export const removeProjectFolder = (path: string) => invoke<Settings>("remove_project_folder", { path });

export async function pickFolder(): Promise<string | null> {
  const picked = await open({ directory: true, multiple: false });
  return typeof picked === "string" ? picked : null;
}

export const authStatus = () => invoke<AuthStatus>("auth_status");
export const startLogin = () => invoke<void>("start_login");
export const logout = () => invoke<void>("logout");
export const checkNow = () => invoke<void>("check_now");
export const getCheckState = () => invoke<CheckStateView>("get_check_state");
export const dismissNewPurchases = () => invoke<CheckStateView>("dismiss_new_purchases");
export const getAutostart = () => invoke<boolean>("get_autostart");
export const setAutostart = (enabled: boolean) => invoke<boolean>("set_autostart", { enabled });
export const onAuthChanged = (f: (s: AuthStatus) => void): Promise<UnlistenFn> =>
  listen<AuthStatus>("auth-changed", (e) => f(e.payload));
export const onCheckState = (f: (s: CheckStateView) => void): Promise<UnlistenFn> =>
  listen<CheckStateView>("check-state", (e) => f(e.payload));
export const openUrl = (url: string) => openerOpenUrl(url);

export type InstallJobView =
  | { kind: "idle" }
  | { kind: "running"; enginePath: string; folder: string; title: string; doneBytes: number; totalBytes: number; job: "plugin" | "engine"; phase: "download" | "swap" | "finish" | "delete" }
  | { kind: "failed"; title: string; message: string }
  | { kind: "done"; title: string; buildVersion: string };

export interface InstallCandidate {
  assetId: string;
  namespace: string;
  artifactId: string;
  title: string;
  buildVersion: string;
}

export interface InstalledEntry {
  enginePath: string;
  folder: string;
  artifactId: string;
  assetId: string;
  namespace: string;
  title: string;
  buildVersion: string;
  previousBuildVersion: string | null;
  installedAt: string;
  hasBackup: boolean;
}

export const updatePlugin = (enginePath: string, artifactId: string) => invoke<void>("update_plugin", { enginePath, artifactId });
export const installPlugin = (enginePath: string, c: InstallCandidate) =>
  invoke<void>("install_plugin", { enginePath, assetId: c.assetId, namespace: c.namespace, artifactId: c.artifactId });
export const undoPlugin = (enginePath: string, folder: string) => invoke<void>("undo_plugin", { enginePath, folder });
export const cancelInstall = () => invoke<void>("cancel_install");
export const getInstallState = () => invoke<InstallJobView>("get_install_state");
export const listInstallCandidates = (enginePath: string) => invoke<InstallCandidate[]>("list_install_candidates", { enginePath });
export const listEasyueInstalled = () => invoke<InstalledEntry[]>("list_easyue_installed");
export const onInstallState = (f: (s: InstallJobView) => void): Promise<UnlistenFn> =>
  listen<InstallJobView>("install-state", (e) => f(e.payload));
