// Tiny toast store: one message at a time.
export const toast = $state({ message: "", visible: false });
let timer: ReturnType<typeof setTimeout> | undefined;

export function showToast(message: string, ms = 4000) {
  toast.message = message;
  toast.visible = true;
  clearTimeout(timer);
  timer = setTimeout(() => (toast.visible = false), ms);
}
