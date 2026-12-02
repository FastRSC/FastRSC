import {readFileSync} from "node:fs";
import {fileURLToPath} from "node:url";

const FILE = fileURLToPath(new URL("target/renderer/renderer.json", import.meta.url));

function root(): string {
    try {
        return (JSON.parse(readFileSync(FILE, "utf8")) as {root: string}).root;
    } catch {
        throw new Error(`${FILE} is missing: run Gradle's :web:frontend:renderer`);
    }
}

/** The rsc-map-renderer checkout whose viewer and live map the pages compile, as Gradle wrote it. */
export const RENDERER = root();
