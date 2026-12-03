// App-wide Epic login + update check state. Rust owns the check and its
// schedule; this store only mirrors the `auth-changed` and `check-state` events.
import {
  authStatus, cancelInstall, checkNow, getCheckState, getInstallState, installPlugin, listEasyueInstalled, onAuthChanged,
  onCheckState, onInstallState, undoPlugin, updatePlugin,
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
});

export const jobRunning = () => jobs.install.kind === "running";

/** "5.8.0-61091793+++UE5+…" -> "5.8.0 (CL 61091793)" */
export const buildLabel = (b: string) => {
  const [ver, rest] = b.split("-", 2);
  const cl = rest?.split("+")[0];
  return cl ? `${ver} (CL ${cl})` : ver;
};

async function reloadInstalled() {
  try {
    jobs.easyueInstalled = await listEasyueInstalled();
  } catch {
    /* keep the old list */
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
  }
}

export const doUpdate = (enginePath: string, artifactId: string) => runJob(() => updatePlugin(enginePath, artifactId));
export const doInstall = (enginePath: string, c: InstallCandidate) => runJob(() => installPlugin(enginePath, c), t.install.done(c.title));
export const doUndo = (enginePath: string, folder: string) => runJob(() => undoPlugin(enginePath, folder), t.install.undone);
export const doCancel = () => cancelInstall().catch(() => {});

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
  });
  onInstallState((s) => (jobs.install = s));
  getInstallState().then((s) => (jobs.install = s)).catch(() => {});
  reloadInstalled();
  authStatus().then((s) => (epic.auth = s)).catch(() => {});
  getCheckState().then((s) => (epic.check = s)).catch(() => {});
}
