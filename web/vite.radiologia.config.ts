import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Build solo de la interfaz de Radiología para el ejecutable Rust: web/dist-radiologia.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": decodeURIComponent(new URL("./src", import.meta.url).pathname) } },
  base: "/",
  build: {
    outDir: "dist-radiologia",
    emptyOutDir: true,
    rollupOptions: { input: { index: fileURLToPath(new URL("./radiologia.html", import.meta.url)) } },
  },
});
