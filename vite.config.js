import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
// mana-font's stylesheet lists each font in 4 old formats (eot, woff, ttf, svg: 3.7 MB together), and
// every one of them was packed into the app. The web views we run in (Android's, WebKitGTK, WebView2)
// all read woff2, so only that is kept (the mana symbols: 187 kB instead of 400 kB loaded at start).
// MPlantin has no woff2: its woff stays.
const manaFontWoff2 = {
  name: "mana-font-woff2",
  enforce: /** @type {const} */ ("pre"),
  /** @param {string} code @param {string} id */
  transform(code, id) {
    if (!id.includes("mana-font/css/mana")) return null;
    return code
      .replace(/@font-face\{font-family:"Mana";[^}]*\}/, '@font-face{font-family:"Mana";src:url("../fonts/mana.woff2?v=1.18.0") format("woff2");font-weight:normal;font-style:normal;font-display:block}')
      .replace(/@font-face\{font-family:"MPlantin";[^}]*\}/, '@font-face{font-family:"MPlantin";src:url("../fonts/mplantin.woff?v=1.18.0") format("woff");font-weight:normal;font-style:normal}');
  },
};

export default defineConfig(() => ({
  plugins: [manaFontWoff2, sveltekit()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
