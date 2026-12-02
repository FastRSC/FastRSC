import {pathToFileURL} from "node:url";
import {RENDERER} from "./renderer.ts";

// The viewer's lint rules, as every package that compiles its sources lints with them.
const {shared, tooltipsOnly} = await import(pathToFileURL(`${RENDERER}/viewer/eslint.config.base.js`).href);

export default [...shared, ...tooltipsOnly];
