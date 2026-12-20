import {defineConfig} from "vite";
import react from "@vitejs/plugin-react";
import {fileURLToPath} from "node:url";

// The page's bundle, which the session proxy's build puts on its classpath as static/.
const STATIC_OUT = process.env.STATIC_OUT ?? "dist";

// In dev, /api is the session proxy's: LIVE_MAP=http://127.0.0.1:43602 pnpm run dev.
const LIVE_MAP = process.env.LIVE_MAP ?? "http://127.0.0.1:43602";

export default defineConfig({
    plugins: [react()],
    resolve: {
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
