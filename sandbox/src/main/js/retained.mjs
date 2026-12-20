// node --expose-gc retained.mjs <runtime.js> <world.wasm> <bundle> <conf> <warm-up ticks> <ticks>: boots the world's
// module on the bundle as the bot lab boots it (lab.ts LabWorld.boot), logs in a bot that walks to a willow and chops it
// over and over, and ticks it as the lab does, one call a tick; prints the heap left after a full collection once the
// warm-up's ticks are done and again after the other ticks, a line each: "heap <tick> <bytes>"; then "logs <n>", the
// willow logs the bot carries.
import fs from "node:fs";
import vm from "node:vm";

const [runtime, wasm, bundle, conf, warmUp, ticks] = process.argv.slice(2);
vm.runInThisContext(fs.readFileSync(runtime, "utf8"), { filename: runtime });
const teavm = await globalThis.TeaVM.wasmGC.load(new Int8Array(fs.readFileSync(wasm)));
const world = teavm.exports;
world.main([]);
await world.boot(new Int8Array(fs.readFileSync(bundle)), conf,
    "lockstep=true\nboot_seed=1\nclock_origin=1735689600000\ndigest=false\nnpc_sleep=true");
await world.seed("1");

// A custom client's frame: its u16 length, counting the opcode, the opcode, the payload.
const frame = (opcode, payload) => new Int8Array(Uint8Array.from([(payload.length + 1) >> 8, (payload.length + 1) & 0xff, opcode,
    ...payload.map((b) => b & 0xff)]).buffer);
const tile = (x, y) => [x >> 8, x, y >> 8, y];
const text = (s) => Array.from(s, (c) => c.charCodeAt(0) & 0xff);
const VERSION = 10009;

// Seers' Village: the willow at 509,439, the tile west of it, and a tile south-west to walk away to.
world.character("username=retained\npassword=lab\ngroup=10\nx=506\ny=440\nlevel=8:30\ninventory=87:1\nbank=");
const conn = world.connect();
const limits = world.loginLimits();
world.send(conn, frame(0, [0, VERSION >>> 24, VERSION >>> 16, VERSION >>> 8, VERSION, ...text("retained"), 10, ...text("lab"), 10,
    0, 0, 0, 0, 0, 0, 0, 0, ...limits]));

const heap = () => {
    globalThis.gc();
    globalThis.gc();
    return process.memoryUsage().heapUsed;
};
const end = Number(warmUp) + Number(ticks);
for (let t = 1; t <= end; t++) {
    if (t % 5 === 0) world.send(conn, frame(67, []));
    if (t % 200 === 0) world.send(conn, frame(187, tile(503, 446)));
    else if (t % 200 === 20) world.send(conn, frame(187, tile(508, 439)));
    else if (t % 200 > 30 && t % 4 === 0) world.send(conn, frame(136, tile(509, 439)));
    await world.tick();
    world.drain(conn);
    if (world.closed(conn)) throw new Error(`the bot was logged out at tick ${t}`);
    if (t === Number(warmUp) || t === end) console.log(`heap ${t} ${heap()}`);
}
const WILLOW_LOGS = 633;
const character = JSON.parse(await world.labCharacter("retained"));
console.log(`logs ${character.inventory.filter((i) => i.item === WILLOW_LOGS).reduce((n, i) => n + i.amount, 0)}`);
// The world's own threads are still parked: nothing more of theirs is wanted.
process.exit(0);
