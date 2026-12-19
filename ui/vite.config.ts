import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 5173,
    strictPort: true,
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules")) {
            if (id.includes("react-dom") || id.includes("\\react\\") || id.includes("/react/")) {
              return "react-vendor";
            }
            if (id.includes("lucide-react")) {
              return "lucide-icons";
            }
            if (id.includes("@tauri-apps")) {
              return "tauri-api";
            }
          }
          return undefined;
        },
      },
    },
  },
});
