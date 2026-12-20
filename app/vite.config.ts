import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  root: "ui",
  plugins: [svelte()],
  build: { outDir: "../dist", emptyOutDir: true },
  // Tauri's dev window loads this exact address, so a busy port must fail
  // instead of moving to the next one.
  server: { port: 1420, strictPort: true },
  clearScreen: false,
});
