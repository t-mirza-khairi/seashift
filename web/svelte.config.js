import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

export default {
  // Memproses TypeScript dan fitur CSS modern di dalam file .svelte
  preprocess: vitePreprocess(),
};
