import { mount } from "svelte";
import App from "./App.svelte";

// No browser right-click menu (Tilbage, Udskriv, Inspicer …) in the app.
window.addEventListener("contextmenu", (e) => e.preventDefault());

mount(App, { target: document.getElementById("app")! });
