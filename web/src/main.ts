import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

// Memasang komponen akar Svelte (App.svelte) ke elemen <div id="app"> di index.html
const app = mount(App, {
  target: document.getElementById("app")!,
});

export default app;
