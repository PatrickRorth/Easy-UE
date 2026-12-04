// The Fab page is a native view on top of EasyUE's own page, so it must be
// hidden whenever a dialog (or another view) should be seen.
export function fabVisible(viewIsFab: boolean, dialogOpen: boolean): boolean {
  return viewIsFab && !dialogOpen;
}

/** Polls the library while a product page is not in it: every 15 s, at most 20 times. */
export const POLL_MS = 15_000;
export const POLL_MAX = 20;
