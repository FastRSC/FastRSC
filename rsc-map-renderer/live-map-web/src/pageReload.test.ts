import assert from "node:assert/strict";
import {test} from "node:test";
import {pageBuild, pageVersion, reloadsFor} from "./pageReload.ts";

void test("a page reloads for another build than its own, once per build", () => {
    assert.equal(reloadsFor("world-B.js", "world-A.js", []), true);
    assert.equal(reloadsFor("world-A.js", "world-A.js", []), false, "its own build");
    assert.equal(reloadsFor("world-B.js", "world-A.js", ["build world-B.js"]), false, "tried once already");
    assert.equal(reloadsFor("world-C.js", "world-A.js", ["build world-B.js"]), true, "a newer build again");
    assert.equal(
        reloadsFor("world-B.js", "world-A.js", ["build world-B.js", "assets 7"]),
        false,
        "another reason since does not let it loop",
    );
    assert.equal(reloadsFor("world-B.js", null, []), false, "a dev build never reloads");
});

void test("the page's build is its entry script's name", () => {
    const doc = (src: string | null) => ({
        querySelector: () => (src == null ? null : {src, getAttribute: () => src}),
    });
    assert.equal(pageBuild(doc("https://example.test/assets/world-l_-h8WC1.js") as never), "world-l_-h8WC1.js");
    assert.equal(pageBuild(doc(null) as never), null);
});

void test("a new bake under the same page is a new version, and the page reloads for it once", () => {
    const opened = pageVersion("world-A.js", ["/c/realm-b/2222", "/c/realm-a/1111"]);
    assert.equal(opened, "world-A.js /c/realm-a/1111 /c/realm-b/2222", "written as the service writes it");
    const served = "world-A.js /c/realm-a/3333 /c/realm-b/2222";
    assert.equal(
        reloadsFor("world-A.js /c/realm-a/1111 /c/realm-b/2222", opened, []),
        false,
        "the same page and bakes",
    );
    assert.equal(reloadsFor(served, opened, []), true, "a realm baked anew, the page unchanged");
    assert.equal(reloadsFor(served, opened, [`build ${served}`]), false, "once");
    assert.equal(pageVersion(null, ["/c/realm-a/1111"]), null, "a dev page has none");
});
