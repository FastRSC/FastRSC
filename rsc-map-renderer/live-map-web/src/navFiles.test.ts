import assert from "node:assert/strict";
import {test} from "node:test";
import {loadNav, navFiles, type NavFiles} from "../../viewer/src/planner/navFiles.ts";

// A realm's assets under a root of its own, as a host serving several worlds sets it.
const underRealm = (path: string) => `/c/uranium/0123abcd${path}`;
const page = "https://maps.test/world/?realm=uranium";

/** `loadNav` over `files`, every fetch and import recorded; each file's body is its URL's bytes. */
async function load(files: NavFiles, status = 200) {
    const fetched: {url: string; init: RequestInit}[] = [];
    const imported: string[] = [];
    const got = await loadNav(
        files,
        (url, init) => {
            fetched.push({url, init});
            return Promise.resolve(new Response(new TextEncoder().encode(url), {status}));
        },
        (url) => {
            imported.push(url);
            return Promise.resolve({url});
        },
    );
    return {got, fetched, imported};
}

void test("the worker reads every planner file under the page's asset root", async () => {
    const files = navFiles(underRealm, page, {stamp: null, revalidate: false});
    // The worker gets the files through postMessage, so they must survive a structured clone.
    const {got, fetched, imported} = await load(structuredClone(files));
    assert.deepEqual(imported, ["https://maps.test/c/uranium/0123abcd/api/nav/wasm-gc-module-runtime.js"]);
    assert.deepEqual(
        fetched.map((f) => f.url),
        [
            "https://maps.test/c/uranium/0123abcd/api/nav/nav.wasm",
            "https://maps.test/c/uranium/0123abcd/api/nav/world.snap.gz",
        ],
    );
    assert.deepEqual(
        fetched.map((f) => f.init),
        [{}, {}],
    );
    assert.equal(new TextDecoder().decode(got.snapshot), "https://maps.test/c/uranium/0123abcd/api/nav/world.snap.gz");
});

void test("a build's stamp goes on every file", async () => {
    const files = navFiles((p) => p, page, {stamp: "f32e90b7", revalidate: false});
    const {fetched, imported} = await load(files);
    for (const url of [...imported, ...fetched.map((f) => f.url)]) {
        assert.match(url, /^https:\/\/maps\.test\/api\/nav\/[a-z.-]+\?v=f32e90b7$/);
    }
});

void test("revalidated files version the runtime by its module", async () => {
    const files = navFiles((p) => p, page, {stamp: null, revalidate: true});
    const one = await load(files);
    assert.deepEqual(
        one.fetched.map((f) => f.init),
        [{cache: "no-cache"}, {cache: "no-cache"}],
    );
    assert.match(one.imported[0], /^https:\/\/maps\.test\/api\/nav\/wasm-gc-module-runtime\.js\?v=[0-9a-f]+$/);
    const other = await load({...files, wasm: `${files.wasm}#another`});
    assert.notEqual(other.imported[0], one.imported[0]);
});

void test("a missing file names its path", async () => {
    const files = navFiles(underRealm, page, {stamp: null, revalidate: false});
    await assert.rejects(load(files, 404), /\/api\/nav\/(nav\.wasm|world\.snap\.gz) → 404/);
});
