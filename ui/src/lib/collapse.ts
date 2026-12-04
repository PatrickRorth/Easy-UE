// Which sections (Motorer, Projekter) are folded in. Remembered between starts.
export type Section = "plugins" | "library" | "newProject";

const key = (s: Section) => `easyue.open.${s}`;

export function isOpen(s: Section): boolean {
  return localStorage.getItem(key(s)) !== "0";
}

export function setOpen(s: Section, open: boolean): void {
  localStorage.setItem(key(s), open ? "1" : "0");
}
