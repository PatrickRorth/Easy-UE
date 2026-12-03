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
  fabUrl: string;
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
export const checkUpdates = () => invoke<UpdateInfo[]>("check_updates");
export const onAuthChanged = (f: (s: AuthStatus) => void): Promise<UnlistenFn> =>
  listen<AuthStatus>("auth-changed", (e) => f(e.payload));
export const onUpdatesChanged = (f: (u: UpdateInfo[]) => void): Promise<UnlistenFn> =>
  listen<UpdateInfo[]>("updates-changed", (e) => f(e.payload));
export const openUrl = (url: string) => openerOpenUrl(url);
