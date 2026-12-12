// node replay.mjs <runtime.js> <world.wasm> <bundle> <script> <out> [<dump tick>]: boots the world's WebAssembly module on
// the bundle as the script says, plays the script (fastrsc.sandbox.Script) and writes each tick's record to <out>, and
// the world's dump after the dump tick.
import fs from "node:fs";
import vm from "node:vm";

const [runtime, wasm, bundle, script, out, dumpAt = "-1"] = process.argv.slice(2);
vm.runInThisContext(fs.readFileSync(runtime, "utf8"), { filename: runtime });
const started = performance.now();
const teavm = await globalThis.TeaVM.wasmGC.load(new Int8Array(fs.readFileSync(wasm)));
teavm.exports.main([]);
const loaded = performance.now();
const records = await teavm.exports.replay(new Int8Array(fs.readFileSync(bundle)), new Int8Array(fs.readFileSync(script)),
    Number(dumpAt));
const done = performance.now();
fs.writeFileSync(out, new Uint8Array(records.buffer, records.byteOffset, records.byteLength));
console.log(`load ${(loaded - started).toFixed(0)} ms, boot and play ${(done - loaded).toFixed(0)} ms, `
    + `heap ${(process.memoryUsage().heapUsed / 1048576).toFixed(0)} MiB`);
// The world's own threads are still parked: nothing more of theirs is wanted.
process.exit(0);
