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
  language: string;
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
export const launchEngine = (enginePath: string) => invoke<void>("launch_engine", { enginePath });
export const getSettings = () => invoke<Settings>("get_settings");
export const setLanguage = (language: string) => invoke<Settings>("set_language", { language });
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
  | { kind: "running"; enginePath: string; folder: string; title: string; doneBytes: number; totalBytes: number; job: "plugin" | "engine" | "project"; phase: "download" | "swap" | "finish" | "delete" | "copy" }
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
  /** Size of the old copy kept for Undo (only in list_easyue_installed). */
  backupBytes?: number;
}

export const updatePlugin = (enginePath: string, artifactId: string) => invoke<void>("update_plugin", { enginePath, artifactId });
export const installPlugin = (enginePath: string, c: InstallCandidate) =>
  invoke<void>("install_plugin", { enginePath, assetId: c.assetId, namespace: c.namespace, artifactId: c.artifactId });
export const undoPlugin = (enginePath: string, folder: string) => invoke<void>("undo_plugin", { enginePath, folder });
export const cancelInstall = () => invoke<void>("cancel_install");
export const getInstallState = () => invoke<InstallJobView>("get_install_state");
export const listInstallCandidates = (enginePath: string) => invoke<InstallCandidate[]>("list_install_candidates", { enginePath });
export const listEasyueInstalled = () => invoke<InstalledEntry[]>("list_easyue_installed");
/** Deletes old copies (ends Undo). No arguments = every plugin. Returns bytes freed. */
export const keepPlugins = (enginePath?: string, folder?: string) => invoke<number>("keep_plugins", { enginePath: enginePath ?? null, folder: folder ?? null });
export const onInstallState = (f: (s: InstallJobView) => void): Promise<UnlistenFn> =>
  listen<InstallJobView>("install-state", (e) => f(e.payload));

// ---- F4: engines ----

export interface PartInfo {
  tag: string;
  label: string;
  bytes: number;
}

export interface EngineUpdateInfo {
  downloadBytes: number;
  etaSeconds: number;
  newParts: PartInfo[];
}

export interface EngineJobInfo {
  enginePath: string;
  appName: string;
  isNew: boolean;
  buildVersion: string;
  /** "plan" (can continue), "installing" or "deleting". */
  state: string;
  canResume: boolean;
}

export interface PartChoice extends PartInfo {
  defaultOn: boolean;
}

export interface PartsView {
  buildVersion: string;
  parts: PartChoice[];
  baseBytes: number;
  defaultFolder: string;
  freeBytes: number | null;
  rateBps: number;
}

export interface EngineExtra {
  parts: string[];
  byEasyue: boolean;
}

export interface EpicSyncView {
  pending: number;
  waitingForEpicClose: boolean;
}

export const updateEngine = (enginePath: string) => invoke<void>("update_engine", { enginePath });
export const resumeEngine = (enginePath: string) => invoke<void>("resume_engine", { enginePath });
export const discardEnginePlan = (enginePath: string) => invoke<void>("discard_engine_plan", { enginePath });
export const engineUpdateInfo = (enginePath: string) => invoke<EngineUpdateInfo>("engine_update_info", { enginePath });
export const listEngineJobs = () => invoke<EngineJobInfo[]>("list_engine_jobs");
export const listInstallableEngines = () => invoke<NewEngine[]>("list_installable_engines");
export const engineParts = (appName: string) => invoke<PartsView>("engine_parts", { appName });
export const installEngine = (appName: string, folder: string, tags: string[]) => invoke<void>("install_engine", { appName, folder, tags });
export const installedParts = (enginePath: string) => invoke<PartsView>("installed_parts", { enginePath });
export const changeEngineParts = (enginePath: string, tags: string[]) => invoke<void>("change_engine_parts", { enginePath, tags });
export const runPrereqs = (enginePath: string) => invoke<void>("run_prereqs", { enginePath });
export const engineSize = (enginePath: string) => invoke<number>("engine_size", { enginePath });
export const deleteEngine = (enginePath: string) => invoke<void>("delete_engine", { enginePath });
export const engineExtra = (enginePath: string) => invoke<EngineExtra>("engine_extra", { enginePath });
export const epicSyncStatus = () => invoke<EpicSyncView>("epic_sync_status");
export const freeSpace = (folder: string) => invoke<number | null>("free_space", { folder });

// ---- F5: Fab store ----

export type BarState =
  | "noProduct"
  | "notOwned"
  | "notFoundAfterWait"
  | "needLogin"
  | "libraryDown"
  | "checking"
  | "kindFailed"
  | "canInstallPlugin"
  | "canAddToProject"
  | "notInstallable";

export interface FabBar {
  state: BarState;
  assetId: string | null;
  title: string | null;
}

export interface AddTarget {
  name: string;
  uprojectPath: string;
  engineVersion: string | null;
  fits: boolean;
  packVersion: string | null;
  alreadyAdded: boolean;
}

export const fabShow = (x: number, y: number, w: number, h: number) => invoke<void>("fab_show", { x, y, w, h });
export const fabHide = () => invoke<void>("fab_hide");
export const fabNav = (action: "back" | "forward" | "reload" | "home") => invoke<void>("fab_nav", { action });
export const fabCurrentUrl = () => invoke<string | null>("fab_current_url");
export const fabBar = (url: string, waitedOut: boolean) => invoke<FabBar>("fab_bar", { url, waitedOut });
export const listAddTargets = (assetId: string) => invoke<AddTarget[]>("list_add_targets", { assetId });
export const addToProject = (assetId: string, uprojectPath: string) => invoke<void>("add_to_project", { assetId, uprojectPath });
export const onFabPage = (f: (url: string) => void): Promise<UnlistenFn> => listen<string>("fab-page", (e) => f(e.payload));
export const onFabInstall = (f: (listingId: string) => void): Promise<UnlistenFn> => listen<string>("fab-install", (e) => f(e.payload));

// F6
export const enginePreview = (enginePath: string) => invoke<string | null>("engine_preview", { enginePath });
export type LibKind = "plugin" | "assetPack" | "project" | "other";
export type LibItem = { assetId: string; title: string; kind: LibKind; categories: string[]; image: string | null; url: string; windows: boolean; engines: string[] };
export const listLibrary = () => invoke<LibItem[]>("list_library");
export type CreateTargets = { defaultParent: string; defaultName: string; engines: { version: string; fits: boolean; packVersion: string | null }[] };
export const createProjectTargets = (assetId: string) => invoke<CreateTargets>("create_project_targets", { assetId });
export const createProject = (assetId: string, parent: string, name: string, engineVersion: string) =>
  invoke<void>("create_project", { assetId, parent, name, engineVersion });
