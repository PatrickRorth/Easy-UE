// App-wide Epic login + update check state. Rust owns the check and its
// schedule; this store only mirrors the `auth-changed` and `check-state` events.
import {
  authStatus, cancelInstall, checkNow, getCheckState, getInstallState, installPlugin, listEasyueInstalled, onAuthChanged,
  onCheckState, onInstallState, undoPlugin, updatePlugin,
  addToProject, changeEngineParts, createProject, deleteEngine, epicSyncStatus, installEngine, listEngineJobs, resumeEngine, updateEngine,
  type EngineJobInfo, type EpicSyncView,
  type AuthStatus, type CheckStateView, type CheckView, type InstallCandidate, type InstalledEntry, type InstallJobView,
} from "./api";
import { t } from "./strings";
import { showToast } from "./toast.svelte";

export const epic = $state({
  auth: { loggedIn: false, displayName: null, offline: false } as AuthStatus,
  check: { lastGood: null, status: { kind: "idle" }, lastSuccess: null } as CheckStateView,
});

/** Plugin install job (F3) and what EasyUE installed (with undo). */
export const jobs = $state({
  install: { kind: "idle" } as InstallJobView,
  easyueInstalled: [] as InstalledEntry[],
  /** Bumped after every finished install or undo: views reload plugin lists. */
  changed: 0,
  /** Engine installs/updates/deletes that were cut off (F4). */
  engineJobs: [] as EngineJobInfo[],
  sync: { pending: 0, waitingForEpicClose: false } as EpicSyncView,
});

export const jobRunning = () => jobs.install.kind === "running";

/** "5.8.0-61091793+++UE5+…" -> "5.8.0 (CL 61091793)" */
export const buildLabel = (b: string) => {
  const [ver, rest] = b.split("-", 2);
  const cl = rest?.split("+")[0];
  return cl ? `${ver} (CL ${cl})` : ver;
};

export async function reloadInstalled() {
  try {
    jobs.easyueInstalled = await listEasyueInstalled();
  } catch {
    /* keep the old list */
  }
}

export async function reloadEngineJobs() {
  try {
    jobs.engineJobs = await listEngineJobs();
  } catch {
    /* keep the old list */
  }
  try {
    jobs.sync = await epicSyncStatus();
  } catch {
    /* keep */
  }
}

async function runJob(f: () => Promise<unknown>, okText?: string) {
  try {
    await f();
    if (okText) showToast(okText);
  } catch (e) {
    showToast(String(e));
  } finally {
    jobs.changed++;
    reloadInstalled();
    reloadEngineJobs();
  }
}

export const doUpdate = (enginePath: string, artifactId: string) => runJob(() => updatePlugin(enginePath, artifactId));
export const doInstall = (enginePath: string, c: InstallCandidate) => runJob(() => installPlugin(enginePath, c), t.install.done(c.title));
export const doUndo = (enginePath: string, folder: string) => runJob(() => undoPlugin(enginePath, folder), t.install.undone);
export const doCancel = () => cancelInstall().catch(() => {});

export const doUpdateEngine = (enginePath: string, name: string) => runJob(() => updateEngine(enginePath), t.motor.updated(name));
export const doInstallEngine = (appName: string, folder: string, tags: string[]) =>
  runJob(() => installEngine(appName, folder, tags), t.motor.installed(engineLabel(appName)));
export const doChangeEngineParts = (enginePath: string, name: string, tags: string[]) =>
  runJob(() => changeEngineParts(enginePath, tags), t.motor.partsChanged(name));
export const doResumeEngine = (enginePath: string, name: string, isNew: boolean) =>
  runJob(() => resumeEngine(enginePath), isNew ? t.motor.installed(name) : t.motor.updated(name));
export const doAddToProject = (assetId: string, uprojectPath: string, title: string, project: string) =>
  runJob(() => addToProject(assetId, uprojectPath), t.fab.add.done(title, project));
export const doCreateProject = (assetId: string, parent: string, name: string, engineVersion: string, title: string) =>
  runJob(() => createProject(assetId, parent, name, engineVersion), t.lib.create.done(title, name));
export const doDeleteEngine = (enginePath: string, name: string) => runJob(() => deleteEngine(enginePath), t.motor.deleted(name));

const normPath = (p: string) => p.replace(/\//g, "\\").replace(/\\+$/, "").toLowerCase();
const clOf = (build: string) => Number(build.split("-")[1]?.split("+")[0] ?? 0);

/** Plugin updates minus those EasyUE already installed (the last check can be older than the install). */
export const pendingPlugins = (v: CheckView | null) =>
  (v?.plugins ?? []).filter(
    (u) =>
      !jobs.easyueInstalled.some(
        (e) =>
          normPath(e.enginePath) === normPath(u.enginePath) &&
          e.folder.toLowerCase() === u.artifactId.toLowerCase() &&
          clOf(e.buildVersion) >= u.latestCl,
      ),
  );

export const total = (v: CheckView | null) =>
  v ? pendingPlugins(v).length + v.engines.length + v.newEngines.length + v.newPurchases.length : 0;

export const isRunning = () => epic.check.status.kind === "running";

/** "UE_5.10" -> "UE 5.10" */
export const engineLabel = (appName: string) => appName.replace(/^UE_/, "UE ");

export async function runCheck() {
  try {
    await checkNow();
  } catch (e) {
    showToast(t.error(e));
  }
}

function applyCheck(s: CheckStateView) {
  const wasFailed = epic.check.status.kind === "failed";
  epic.check = s;
  if (s.status.kind === "failed" && !wasFailed && document.visibilityState === "visible") {
    showToast(t.updates.failed(s.status.message));
  }
}

let started = false;
export function initEpic() {
  if (started) return;
  started = true;
  onAuthChanged((s) => (epic.auth = s));
  onCheckState((s) => {
    applyCheck(s);
    reloadInstalled();
    reloadEngineJobs();
  });
  onInstallState((s) => (jobs.install = s));
  getInstallState().then((s) => (jobs.install = s)).catch(() => {});
  reloadInstalled();
  reloadEngineJobs();
  authStatus().then((s) => (epic.auth = s)).catch(() => {});
  getCheckState().then((s) => (epic.check = s)).catch(() => {});
}
