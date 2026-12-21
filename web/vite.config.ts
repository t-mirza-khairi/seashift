import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

// Saat `npm run dev`, panggilan /api diteruskan ke server Rust.
export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  server: { proxy: { "/api": "http://localhost:8080" } },
  build: {
    target: "es2022",
    cssMinify: true,
  },
});
