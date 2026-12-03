// App-wide Epic login + Fab update state. Lives outside the views, so
// switching views never re-runs the check.
import { authStatus, checkUpdates, onAuthChanged, onUpdatesChanged, type AuthStatus, type UpdateInfo } from "./api";
import { t } from "./strings";
import { showToast } from "./toast.svelte";

export const epic = $state({
  auth: { loggedIn: false, displayName: null } as AuthStatus,
  checking: false,
  /** null = no successful check yet (or the last one failed): pill hidden. */
  updates: null as UpdateInfo[] | null,
});

export async function runCheck() {
  if (!epic.auth.loggedIn || epic.checking) return;
  epic.checking = true;
  try {
    epic.updates = await checkUpdates();
  } catch (e) {
    epic.updates = null;
    showToast(t.updates.failed(String(e)));
  } finally {
    epic.checking = false;
  }
}

function applyAuth(s: AuthStatus) {
  const wasIn = epic.auth.loggedIn;
  epic.auth = s;
  if (!s.loggedIn) epic.updates = null;
  else if (!wasIn) runCheck();
}

let started = false;
export function initEpic() {
  if (started) return;
  started = true;
  onAuthChanged(applyAuth);
  onUpdatesChanged((u) => (epic.updates = u));
  authStatus().then(applyAuth).catch(() => {});
}
