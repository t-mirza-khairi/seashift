import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Saat `npm run dev`, panggilan /api diteruskan ke server Rust.
export default defineConfig({
  plugins: [react()],
  server: { proxy: { "/api": "http://localhost:8080" } },
});
