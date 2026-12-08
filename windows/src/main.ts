import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";

// No browser context menu in the flyout (release only; keep it for devtools in dev).
if (!import.meta.env.DEV) {
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

export default mount(App, { target: document.getElementById("app")! });
