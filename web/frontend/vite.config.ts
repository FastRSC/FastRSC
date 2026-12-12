import {defineConfig} from "vite";
import react from "@vitejs/plugin-react";
import {fileURLToPath} from "node:url";
import {RENDERER} from "./renderer.ts";

// One page per build: PAGE (src/<PAGE>/index.html) at BASE, into STATIC_OUT, as :web:frontend's bundle tasks run it.
// In dev, PAGE=home npm run dev, with /api the website's: WEB=http://127.0.0.1:43620 by default.
const PAGE = process.env.PAGE ?? "home";
const BASE = process.env.BASE ?? "/";
const STATIC_OUT = process.env.STATIC_OUT ?? `dist/${PAGE}`;
const WEB = process.env.WEB ?? "http://127.0.0.1:43620";

export default defineConfig({
    root: fileURLToPath(new URL(`src/${PAGE}`, import.meta.url)),
    base: BASE,
    // The libraries resolve the map's API and assets under BASE_URL (the viewer's deploy base), which the website
    // serves at its root whatever page they are on; the bundle's own files stay under BASE.
    define: {"import.meta.env.BASE_URL": JSON.stringify("/")},
    plugins: [react()],
    resolve: {
        alias: [
            {find: /^@world3d$/, replacement: `${RENDERER}/viewer/src/index.ts`},
            {find: /^@world3d\/(.*)$/, replacement: `${RENDERER}/viewer/src/$1`},
            {find: /^@livemap$/, replacement: `${RENDERER}/live-map-web/src/index.ts`},
            {find: /^@livemap\/(.*)$/, replacement: `${RENDERER}/live-map-web/src/$1`},
            // The stock game GUI's assets, which Gradle's :web:frontend:stockAssets copies there.
            {find: /^@stock\/(.*)$/, replacement: fileURLToPath(new URL("target/stock/$1", import.meta.url))},
            // The world's WebAssembly module and its runtime, which Gradle's :web:frontend:worldModule copies there.
            {find: /^@sandbox\/(.*)$/, replacement: fileURLToPath(new URL("target/sandbox/$1", import.meta.url))},
        ],
        // One copy of each, this package's, for the libraries' sources and the pages alike.
        dedupe: [
            "react",
            "react-dom",
            "@floating-ui/react",
            "@base-ui/react",
            "leaflet",
            "react-leaflet",
            "@react-leaflet/core",
        ],
    },
    // The viewer's planner worker loads the TeaVM runtime with a dynamic import(), which needs a module worker.
    worker: {format: "es"},
    build: {
        // The bot language's compiler is instantiated with a top-level await (lab/bots/lang/compiler.ts).
        target: "es2022",
        outDir: fileURLToPath(new URL(STATIC_OUT, new URL("./", import.meta.url))),
        emptyOutDir: true,
        sourcemap: true,
    },
    server: {
        port: 5175,
        // The libraries' sources sit in the checkout; their workers are fetched by URL, outside the import graph.
        fs: {allow: [fileURLToPath(new URL("./", import.meta.url)), RENDERER]},
        proxy: {
            "/api": {target: WEB, changeOrigin: false, ws: true},
            "/c": {target: WEB, changeOrigin: false},
        },
    },
});
