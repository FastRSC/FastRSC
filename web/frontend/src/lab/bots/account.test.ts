import assert from "node:assert/strict";
import {describe, test} from "node:test";
import {AccountFiles, conflictName, memoryKeep, Refused, type Remote} from "./account.ts";
import {Workspace} from "./workspace.ts";

/** The website's script files as HostedEndpoints keeps them: each write a new version of one sequence. */
class FakeAccount implements Remote {
    readonly files = new Map<string, {text: string; version: number}>();
    seq = 0;
    writes: {path: string; at: number}[] = [];
    /** Out of reach while set. */
    down = false;
    /** The most bytes a file may have. */
    most = Infinity;

    private reach(): void {
        if (this.down) throw new Refused(0, "unreachable", "down", null, null);
    }
    private stale(path: string, base: number): void {
        const now = this.files.get(path)?.version ?? 0;
        if (now !== base) throw new Refused(409, "stale", `${path} is at ${String(now)}`, now, null);
    }
    list() {
        this.reach();
        return Promise.resolve([...this.files].map(([path, f]) => ({path, version: f.version})));
    }
    read(path: string) {
        this.reach();
        const f = this.files.get(path);
        return Promise.resolve(f ? {...f} : null);
    }
    write(path: string, text: string, base: number) {
        this.reach();
        this.stale(path, base);
        if (text.length > this.most) throw new Refused(413, "too_big", "too big", null, null);
        this.writes.push({path, at: Date.now()});
        const version = ++this.seq;
        this.files.set(path, {text, version});
        return Promise.resolve(version);
    }
    remove(path: string, base: number) {
        this.reach();
        this.stale(path, base);
        this.files.delete(path);
        return Promise.resolve();
    }
    /** A write made elsewhere. */
    put(path: string, text: string) {
        this.files.set(path, {text, version: ++this.seq});
    }
}

async function eventually(what: string, check: () => boolean | Promise<boolean>, ms = 5000): Promise<void> {
    const end = Date.now() + ms;
    while (!(await check())) {
        if (Date.now() > end) assert.fail(`never: ${what}`);
        await new Promise((r) => setTimeout(r, 10));
    }
}

const open = (account: FakeAccount, keep = memoryKeep(), everyMs = 20) =>
    AccountFiles.open(keep, account, {key: "test.", everyMs});

void describe("the account's files", () => {
    void test("come from the account, and an edit here goes there over the version it was made on", async () => {
        const account = new FakeAccount();
        account.put("woodcutter.ts", "// one\n");
        const a = await open(account);
        await eventually("listed", async () => (await a.folder.list()).files.length === 1);
        const read = await a.folder.read("woodcutter.ts");
        assert.equal(read?.text, "// one\n");
        assert.ok(read);
        assert.ok((await a.folder.write("woodcutter.ts", "// two\n", read.rev)).ok);
        await eventually("written", () => account.files.get("woodcutter.ts")?.text === "// two\n");
        await eventually("synced", () => a.state().state === "synced");
        a.close();
    });

    void test("write a file at most once a second", async () => {
        const account = new FakeAccount();
        const a = await open(account, memoryKeep(), 300);
        await a.pull();
        let rev: string | null = null;
        for (let i = 0; i < 6; i++) {
            const r = await a.folder.write("a.ts", `// ${String(i)}\n`, rev);
            assert.ok(r.ok);
            rev = r.rev;
            await new Promise((done) => setTimeout(done, 50));
        }
        await eventually("the last written", () => account.files.get("a.ts")?.text === "// 5\n");
        const at = account.writes.map((w) => w.at);
        assert.ok(at.length <= 3, `${String(at.length)} writes`);
        for (let i = 1; i < at.length; i++)
            assert.ok(at[i] - at[i - 1] >= 290, `${String(at[i] - at[i - 1])} ms apart`);
        a.close();
    });

    void test("keep both sides of a second writer's write: the account's as the file, its own as a copy", async () => {
        const account = new FakeAccount();
        account.put("fisher.ts", "// base\n");
        const one = await open(account);
        const two = await open(account);
        await one.pull();
        await two.pull();
        const base = await one.folder.read("fisher.ts");
        assert.ok(base);
        await one.folder.write("fisher.ts", "// one\n", base.rev);
        await eventually("one written", () => account.files.get("fisher.ts")?.text === "// one\n");
        let heard = 0;
        two.folder.watch(() => heard++);
        await two.folder.write("fisher.ts", "// two\n", base.rev);
        await eventually("two's copy written", () => account.files.get("fisher (conflict).ts")?.text === "// two\n");
        assert.equal((await two.folder.read("fisher.ts"))?.text, "// one\n");
        assert.equal((await two.folder.read("fisher (conflict).ts"))?.text, "// two\n");
        assert.deepEqual(two.state().conflicts, [{path: "fisher.ts", copy: "fisher (conflict).ts"}]);
        assert.ok(heard > 0, "the page told");
        two.dismiss("fisher (conflict).ts");
        assert.deepEqual(two.state().conflicts, []);
        one.close();
        two.close();
    });

    void test("take in what changed there and drop what went there, an edit here kept", async () => {
        const account = new FakeAccount();
        account.put("a.ts", "// a\n");
        account.put("b.ts", "// b\n");
        account.put("c.ts", "// c\n");
        const a = await open(account);
        await a.pull();
        const c = await a.folder.read("c.ts");
        assert.ok(c);
        account.down = true;
        await a.folder.write("c.ts", "// c here\n", c.rev);
        await eventually("offline", () => a.state().state === "offline");
        account.down = false;
        account.put("a.ts", "// a there\n");
        account.files.delete("b.ts");
        account.files.delete("c.ts");
        await a.pull();
        assert.equal((await a.folder.read("a.ts"))?.text, "// a there\n");
        assert.equal(await a.folder.read("b.ts"), null);
        await eventually("the edit made again", () => account.files.get("c.ts")?.text === "// c here\n");
        a.close();
    });

    void test("keep edits made offline, and write them once the account answers", async () => {
        const account = new FakeAccount();
        const keep = memoryKeep();
        const a = await open(account, keep);
        await a.pull();
        account.down = true;
        assert.ok((await a.folder.write("miner.ts", "// mine\n", null)).ok);
        await eventually("offline", () => a.state().state === "offline");
        a.close();
        account.down = false;
        const b = await open(account, keep);
        assert.equal((await b.folder.read("miner.ts"))?.text, "// mine\n", "kept in the browser");
        await eventually("written", () => account.files.get("miner.ts")?.text === "// mine\n");
        b.close();
    });

    void test("send deletions and moves, and keep a file changed there since it was deleted here", async () => {
        const account = new FakeAccount();
        account.put("lib/walk.ts", "// walk\n");
        account.put("old.ts", "// old\n");
        account.put("x.ts", "// x\n");
        const a = await open(account);
        await a.pull();
        await a.folder.rename("lib", "library");
        await a.folder.remove("old.ts");
        await eventually(
            "moved and deleted",
            () => ["library/walk.ts", "x.ts"].every((p) => account.files.has(p)) && account.files.size === 2,
        );
        account.down = true;
        await a.folder.remove("x.ts");
        await eventually("offline", () => a.state().state === "offline");
        account.put("x.ts", "// x there\n");
        account.down = false;
        await a.pull();
        await eventually("taken back", async () => (await a.folder.read("x.ts"))?.text === "// x there\n");
        assert.ok(account.files.has("x.ts"));
        a.close();
    });

    void test("say why the account refused a file, and try it again once it changes", async () => {
        const account = new FakeAccount();
        account.most = 10;
        const a = await open(account);
        await a.pull();
        const r = await a.folder.write("big.ts", "// far too long\n", null);
        assert.ok(r.ok);
        await eventually("refused", () => a.state().refused.get("big.ts") === "too big");
        assert.equal(account.files.size, 0);
        await a.folder.write("big.ts", "// ok\n", r.rev);
        await eventually("written", () => account.files.get("big.ts")?.text === "// ok\n");
        assert.equal(a.state().refused.size, 0);
        a.close();
    });

    void test("take in the browser's own files, one the account has otherwise as its copy", async () => {
        const account = new FakeAccount();
        account.put("same.ts", "// same\n");
        account.put("other.ts", "// theirs\n");
        const a = await open(account);
        await a.pull();
        await a.adopt(
            new Map([
                ["same.ts", "// same\n"],
                ["other.ts", "// mine\n"],
                ["new.ts", "// new\n"],
            ]),
            ["empty"],
        );
        await eventually("written", () => account.files.has("new.ts") && account.files.has("other (conflict).ts"));
        assert.equal(account.files.get("other.ts")?.text, "// theirs\n");
        assert.equal(account.files.get("other (conflict).ts")?.text, "// mine\n");
        assert.ok((await a.folder.list()).dirs.includes("empty"));
        a.close();
    });

    void test("keep a file written while a listing that missed it was on its way", async () => {
        const account = new FakeAccount();
        const list = account.list.bind(account);
        account.list = async () => {
            const l = await list();
            await new Promise((r) => setTimeout(r, 100));
            return l;
        };
        const a = await open(account);
        await a.adopt(new Map([["new.ts", "// new\n"]]), []);
        await eventually("written", () => account.files.has("new.ts"));
        await a.pull();
        assert.equal((await a.folder.read("new.ts"))?.text, "// new\n");
        a.close();
    });

    void test("go out when the account refuses the page", async () => {
        const account = new FakeAccount();
        account.list = () => Promise.reject(new Refused(401, "unauthorized", "sign in", null, null));
        const a = await open(account);
        await eventually("out", () => a.state().state === "out");
        a.close();
    });

    void test("under a workspace: an edit saved, the account's change shown", async () => {
        const account = new FakeAccount();
        account.put("bot.ts", "// one\n");
        const a = await open(account);
        await a.pull();
        const w = await Workspace.open(a.folder, 10);
        w.edit("bot.ts", "// edited\n");
        await eventually("written", () => account.files.get("bot.ts")?.text === "// edited\n");
        account.put("bot.ts", "// there\n");
        await a.pull();
        await eventually("shown", () => w.all.get("bot.ts") === "// there\n");
        w.close();
        a.close();
    });

    void test("name conflict copies after the file", () => {
        const taken = new Set(["a (conflict).ts"]);
        assert.equal(
            conflictName("dir/a.ts", () => false),
            "dir/a (conflict).ts",
        );
        assert.equal(
            conflictName("a.ts", (p) => taken.has(p)),
            "a (conflict 2).ts",
        );
    });
});
