import { mount } from "svelte";
import App from "./App.svelte";
import { getSettings } from "./lib/api";
import { setLang } from "./lib/strings";

// No browser right-click menu (Back, Print, Inspect …) in the app.
window.addEventListener("contextmenu", (e) => e.preventDefault());
// Nothing in the app can be dragged (images, links, marked text).
window.addEventListener("dragstart", (e) => e.preventDefault());

// The language must be known before the first render (texts are read at mount).
getSettings()
  .then((s) => setLang(s.language))
  .catch(() => setLang("en"))
  .finally(() => mount(App, { target: document.getElementById("app")! }));
