// node main.mjs <runtime.js> <module.wasm>: runs a module's main method, its output on stdout.
import fs from "node:fs";
import vm from "node:vm";

const [runtime, wasm] = process.argv.slice(2);
vm.runInThisContext(fs.readFileSync(runtime, "utf8"), { filename: runtime });
const teavm = await globalThis.TeaVM.wasmGC.load(new Int8Array(fs.readFileSync(wasm)));
teavm.exports.main([]);
