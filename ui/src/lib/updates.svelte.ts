// App-wide Epic login + update check state. Rust owns the check and its
// schedule; this store only mirrors the `auth-changed` and `check-state` events.
import { authStatus, checkNow, getCheckState, onAuthChanged, onCheckState, type AuthStatus, type CheckStateView, type CheckView } from "./api";
import { t } from "./strings";
import { showToast } from "./toast.svelte";

export const epic = $state({
  auth: { loggedIn: false, displayName: null, offline: false } as AuthStatus,
  check: { lastGood: null, status: { kind: "idle" }, lastSuccess: null } as CheckStateView,
});

export const total = (v: CheckView | null) =>
  v ? v.plugins.length + v.engines.length + v.newEngines.length + v.newPurchases.length : 0;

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
  onCheckState(applyCheck);
  authStatus().then((s) => (epic.auth = s)).catch(() => {});
  getCheckState().then((s) => (epic.check = s)).catch(() => {});
}
