//
//  vite.config.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-11.
//

import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  build: { rollupOptions: { input: ["index.html", "prototype.html"] } },
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
