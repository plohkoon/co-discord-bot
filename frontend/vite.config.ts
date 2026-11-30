import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// The Rust server renders the HTML shell and links to these assets (see
// crates/web/src/assets.rs), so there is no index.html: the entry is app.tsx,
// and the manifest tells the server what the build produced.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { "@": path.resolve(import.meta.dirname, "src") },
  },
  build: {
    manifest: true,
    outDir: "dist",
    emptyOutDir: true,
    rollupOptions: { input: "src/app.tsx" },
  },
  server: {
    port: 5173,
    strictPort: true,
    // Pages are served from the Rust app's origin, so URLs Vite writes into
    // CSS/JS must point back here explicitly.
    origin: "http://localhost:5173",
  },
});
