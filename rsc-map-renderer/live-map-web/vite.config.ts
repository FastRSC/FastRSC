import {defineConfig} from "vite";
import react from "@vitejs/plugin-react";
import {fileURLToPath} from "node:url";

// The page's bundle, which the session proxy's build puts on its classpath as static/.
const STATIC_OUT = process.env.STATIC_OUT ?? "dist";

const WORLD3D_VIEWER = fileURLToPath(new URL("../viewer/src/index.ts", import.meta.url));
const WORLD3D_SRC = fileURLToPath(new URL("../viewer/src", import.meta.url));
const LIVE_MAP_LIB = fileURLToPath(new URL("src/index.ts", import.meta.url));

// In dev, /api is the session proxy's: LIVE_MAP=http://127.0.0.1:43602 npm run dev.
const LIVE_MAP = process.env.LIVE_MAP ?? "http://127.0.0.1:43602";

export default defineConfig({
    plugins: [react()],
    resolve: {
        // `@world3d/<file>` is one of the viewer's files alone, which a page imports without the rest of the viewer.
        alias: [
            {find: /^@world3d$/, replacement: WORLD3D_VIEWER},
            {find: /^@world3d\/(.*)$/, replacement: `${WORLD3D_SRC}/$1`},
            {find: /^@livemap$/, replacement: LIVE_MAP_LIB},
        ],
        dedupe: ["react", "react-dom", "@floating-ui/react", "@base-ui/react"],
    },
    // The planner worker loads the TeaVM runtime with a dynamic import(), which needs a module worker.
    worker: {format: "es"},
    build: {
        outDir: STATIC_OUT,
        emptyOutDir: true,
        sourcemap: true,
        rollupOptions: {input: fileURLToPath(new URL("index.html", import.meta.url))},
    },
    server: {
        port: 5174,
        // The viewer's sources sit beside this package; its workers are fetched by URL, outside the import graph.
        fs: {allow: [fileURLToPath(new URL("..", import.meta.url))]},
        proxy: {
            "/api": {target: LIVE_MAP, changeOrigin: false, ws: true},
        },
    },
});
