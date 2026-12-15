import { mount } from "svelte";
import App from "./App.svelte";
import "./themes.css";
import "./style.css";
try {
  const saved = localStorage.getItem("kalasetu.theme");
  if (saved && ["pearl", "midnight", "tplusplus"].includes(saved))
    document.documentElement.dataset.theme = saved;
} catch {
  /* Use Pearl when storage is unavailable. */
}
mount(App, { target: document.getElementById("app")! });
