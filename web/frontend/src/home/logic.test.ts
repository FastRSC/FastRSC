import assert from "node:assert/strict";
import {test} from "node:test";
import type {Account, World} from "./api.ts";
import {
    afterWelcome,
    AUCTIONS_FIRST,
    cardMapHref,
    each,
    shownListings,
    anchorOf,
    linkAttrs,
    ago,
    browserName,
    requestedAgo,
    codeChars,
    sinceUse,
    defaultWorld,
    lasted,
    nextAccount,
    detectOs,
    filterRows,
    floorPoint,
    hiscoreTableOf,
    hiscoreTableParam,
    hiscoreTables,
    launcherFor,
    repaged,
    pageLinks,
    playAs,
    playHref,
    rows,
    safeReturn,
    sanction,
    skillNames,
    sortClick,
    sortWorlds,
    busiestUnknown,
    worldNameExtra,
} from "./logic.ts";

function world(n: number, players: number | null, p50: number | null, live = true): World {
    return {
        world: n,
        realm: "radium",
        name: String(n),
        live,
        players,
        full: false,
        tickMs: 640,
        tick: p50 == null ? null : {p50Ms: p50, p95Ms: p50 * 2},
        browser: false,
        pending: false,
    };
}

void test("a sign-in's request is just now, then minutes ago", () => {
    assert.equal(requestedAgo(0), "just now");
    assert.equal(requestedAgo(59), "just now");
    assert.equal(requestedAgo(60), "1 min ago");
    assert.equal(requestedAgo(5 * 60 + 30), "5 min ago");
    assert.equal(requestedAgo(-3), "just now", "a clock behind is now");
});

void test("worlds sort by players or number, either way round, the ones down last", () => {
    const ws = [world(1, 5, 40), world(2, 300, 200), world(3, null, null, false), world(4, 300, 90)];
    const order = (by: "players" | "world", desc: boolean) => sortWorlds(ws, {by, desc}).map((w) => w.world);
    assert.deepEqual(order("players", true), [2, 4, 1, 3], "a tie by number");
    assert.deepEqual(order("players", false), [1, 2, 4, 3]);
    assert.deepEqual(order("world", false), [1, 2, 4, 3]);
    assert.deepEqual(order("world", true), [4, 2, 1, 3], "down last either way");
});

void test("a heading's click sorts by its column its first way, again the other way round", () => {
    const s = sortClick({by: "name", desc: false}, "total", true);
    assert.deepEqual(s, {by: "total", desc: true});
    assert.deepEqual(sortClick(s, "total", true), {by: "total", desc: false});
    assert.deepEqual(sortClick({by: "name", desc: false}, "name", false), {by: "name", desc: true});
});

void test("a realm's busiest world is unknown while the worlds are to come or one of its feeds is unheard", () => {
    const ws = [world(1, 0, 4), {...world(2, null, null, false), pending: true}, world(3, 0, 4)];
    assert.equal(busiestUnknown([1, 2], null), true);
    assert.equal(busiestUnknown([1, 2], ws), true);
    assert.equal(busiestUnknown([1, 3], ws), false, "another realm's pending world");
});

const NOW = 1_800_000_000_000;

function account(name: string, chars: [string, number, number | null, number][]): Account {
    return {
        name,
        createdMs: 0,
        characters: chars.map(([realm, total, world, seen]) => ({
            realm,
            totalLevel: total,
            combatLevel: 3,
            questPoints: 0,
            online: world == null ? null : {world, worldName: String(world)},
            lastSeenMs: seen,
            lastWorld: world ?? null,
        })),
    };
}

void test("characters filter by name and online, and sort by any column either way, a tie by name", () => {
    const all = rows([
        account("Mossy", [["radium", 1204, 2, NOW]]),
        account("Pebble", [["radium", 140, null, NOW - 60_000]]),
        account("Moss", [["radium", 612, null, NOW - 7_200_000]]),
        account("Pebbles", [["radium", 0, null, 0]]),
    ]);
    const names = (q: string, online: boolean, by: "name" | "combat" | "total" | "seen", desc: boolean) =>
        filterRows(all, q, online, {by, desc}).map((c) => c.account);
    assert.deepEqual(names("", false, "name", false), ["Moss", "Mossy", "Pebble", "Pebbles"]);
    assert.deepEqual(names("", false, "name", true), ["Pebbles", "Pebble", "Mossy", "Moss"]);
    assert.deepEqual(names("", false, "seen", true), ["Mossy", "Pebble", "Moss", "Pebbles"], "online first");
    assert.deepEqual(names("", false, "seen", false), ["Pebbles", "Moss", "Pebble", "Mossy"]);
    assert.deepEqual(names("peb", false, "name", false), ["Pebble", "Pebbles"]);
    assert.deepEqual(names("", true, "total", true), ["Mossy"]);
    assert.deepEqual(
        filterRows(all, "", false, {by: "total", desc: true}).map((c) => c.totalLevel),
        [1204, 612, 140, 0],
    );
    assert.deepEqual(names("", false, "combat", true), ["Moss", "Mossy", "Pebble", "Pebbles"], "all level 3: by name");
});

void test("by last seen, a character never logged in sorts by when its account was made", () => {
    const fresh = {...account("Fresh", [["radium", 0, null, 0]]), createdMs: NOW - 1000};
    const all = rows([account("Mossy", [["radium", 1204, null, NOW - 60_000]]), fresh]);
    assert.deepEqual(
        filterRows(all, "", false, {by: "seen", desc: true}).map((c) => c.account),
        ["Fresh", "Mossy"],
    );
});

void test("last seen, in the largest whole unit", () => {
    assert.equal(ago(0, NOW), "—");
    assert.equal(ago(NOW - 20_000, NOW), "now");
    assert.equal(ago(NOW - 5 * 60_000, NOW), "5 m");
    assert.equal(ago(NOW - 3 * 3_600_000, NOW), "3 h");
    assert.equal(ago(NOW - 12 * 86_400_000, NOW), "12 d");
    assert.equal(lasted(NOW - 20_000, NOW), "0 m");
    assert.equal(lasted(NOW - 90 * 60_000, NOW), "1 h");
});

void test("a character's skills by the world's order, the extra two only where both are", () => {
    assert.equal(skillNames(18).at(-1), "thieving");
    assert.deepEqual(skillNames(20).slice(18), ["runecraft", "harvesting"]);
    assert.deepEqual(skillNames(19).slice(17), ["thieving", null]);
});

void test("the system a browser says it is", () => {
    assert.equal(detectOs("Mozilla/5.0 (X11; Linux x86_64)"), "linux");
    assert.equal(detectOs("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), "windows");
    assert.equal(detectOs("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)"), "macos");
    assert.equal(detectOs("Mozilla/5.0 (Linux; Android 14)"), null);
    assert.equal(detectOs("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)"), null);
});

void test("a system's launcher, and the world a realm's page opens on", () => {
    assert.deepEqual(launcherFor("linux"), [
        {
            url: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.flatpak",
            name: "Flatpak",
        },
        {
            url: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-linux-x64.tar.gz",
            name: "Program",
        },
    ]);
    assert.deepEqual(launcherFor("windows"), [
        {url: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-windows-x64.exe"},
    ]);
    assert.deepEqual(launcherFor("macos"), [
        {
            url: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-arm64.zip",
            name: "Apple silicon",
        },
        {
            url: "https://github.com/FastRSC/FastRSC/releases/latest/download/fastrsc-launcher-macos-x64.zip",
            name: "Intel",
        },
    ]);
    assert.equal(launcherFor(null), null);
    const ws = [world(1, 5, 40), world(2, 300, 200), world(3, null, null, false)];
    assert.equal(defaultWorld([1, 2, 3], ws), 2);
    assert.equal(defaultWorld([3], ws), 3, "none live: the first");
    assert.equal(defaultWorld([1, 2], null), 1);
    assert.equal(defaultWorld([], ws), null);
});

void test("a tile on the ground floor's image, mirrored west to east", () => {
    const f = {width: 1008, floorHeight: 944};
    assert.deepEqual(floorPoint(0, 0, f), {x: 1007.5 / 1008, y: 0.5 / 944});
    assert.deepEqual(floorPoint(1007, 943, f), {x: 0.5 / 1008, y: 943.5 / 944});
    assert.equal(floorPoint(10, 944, f), null);
});

void test("a sanction in force, a ban first", () => {
    const none = {bannedUntil: 0, muteExpires: 0, globalMute: 0};
    assert.equal(sanction(none, NOW), null);
    assert.deepEqual(sanction({...none, bannedUntil: -1}, NOW), {kind: "Banned", until: null, reason: null});
    assert.deepEqual(sanction({...none, bannedUntil: NOW + 1, banReason: "botting"}, NOW), {
        kind: "Banned",
        until: NOW + 1,
        reason: "botting",
    });
    assert.deepEqual(sanction({...none, muteExpires: NOW + 1, banReason: "botting"}, NOW), {
        kind: "Muted",
        until: NOW + 1,
        reason: null,
    });
    assert.equal(sanction({...none, muteExpires: NOW - 1}, NOW), null);
});

void test("the hiscores' tables: Overall, Fighting, then each skill after hits, the extra two where the realm has them", () => {
    const authentic = hiscoreTables(18).map((t) => t.label);
    assert.deepEqual(authentic.slice(0, 4), ["Overall", "Fighting", "Ranged", "Prayer"]);
    assert.equal(authentic.length, 16);
    assert.ok(!authentic.includes("Attack") && !authentic.includes("Hits"));
    assert.deepEqual(hiscoreTables(20).slice(-2), [
        {key: "skill:18", label: "Runecrafting", skill: "runecraft"},
        {key: "skill:19", label: "Harvesting", skill: "harvesting"},
    ]);
    assert.equal(hiscoreTables(18)[1].key, "skill:3");
});

void test("page links: the first, the last, and two either side, gaps marked", () => {
    assert.deepEqual(pageLinks(1, 1), [1]);
    assert.deepEqual(pageLinks(1, 4), [1, 2, 3, 4]);
    assert.deepEqual(pageLinks(4, 7), [1, 2, 3, 4, 5, 6, 7]);
    assert.deepEqual(pageLinks(1, 20), [1, 2, 3, 4, 5, null, 20]);
    assert.deepEqual(pageLinks(4, 20), [1, 2, 3, 4, 5, null, 20]);
    assert.deepEqual(pageLinks(5, 20), [1, null, 4, 5, 6, null, 20]);
    assert.deepEqual(pageLinks(10, 20), [1, null, 9, 10, 11, null, 20]);
    assert.deepEqual(pageLinks(17, 20), [1, null, 16, 17, 18, 19, 20]);
    assert.deepEqual(pageLinks(20, 20), [1, null, 16, 17, 18, 19, 20]);
    for (let p = 1; p <= 200; p++) assert.equal(pageLinks(p, 200).length, 7, `page ${p} of 200`);
});

void test("a row's Play: the browser client on the world given, as the character", () => {
    assert.equal(playHref(1002, "Wren"), "/play/web?world=1002&character=Wren");
    assert.equal(playHref(null, "Big Wren"), "/play/web?character=Big%20Wren", "a space encoded");
});

void test("a world's name says only what its realm and number do not", () => {
    const kimchi = {key: "kimchi", name: "Kimchi"};
    assert.equal(worldNameExtra("Kimchi 1001", 1001, kimchi), null);
    assert.equal(worldNameExtra("kimchi-1001", 1001, kimchi), null);
    assert.equal(worldNameExtra("1001", 1001, kimchi), null);
    assert.equal(worldNameExtra("Kimchi 1001 PvP", 1001, kimchi), "PvP");
    assert.equal(worldNameExtra("Members", 1001, kimchi), "Members");
});

void test("the browser client logs in as the character asked for, else the one seen last", () => {
    const acc = (id: number, made: number, chars: [string, number][]): Account => ({
        name: `A${id}`,
        createdMs: made,
        characters: chars.map(([realm, seen]) => ({
            realm,
            totalLevel: 0,
            combatLevel: 3,
            questPoints: 0,
            online: null,
            lastSeenMs: seen,
            lastWorld: null,
        })),
    });
    const accounts = [
        acc(1, 100, [
            ["radium", 5000],
            ["kimchi", 0],
        ]),
        acc(2, 200, [
            ["radium", 0],
            ["kimchi", 0],
        ]),
    ];
    assert.equal(playAs(accounts, "radium", "A2"), "A2");
    assert.equal(playAs(accounts, "radium", "a2"), "A2", "the name in any case, as the account spells it");
    assert.equal(playAs(accounts, "radium", "Nobody"), "A1", "no such account: the one seen last");
    assert.equal(playAs(accounts, "radium", null), "A1");
    assert.equal(playAs(accounts, "kimchi", null), "A2", "none seen: the newest account's");
    assert.equal(playAs([], "radium", null), null);
});

void test("a page to go back to after signing in is a path of the site's own, else none", () => {
    assert.equal(safeReturn("/play/web?world=1&character=Wren"), "/play/web?world=1&character=Wren");
    assert.equal(safeReturn("/characters#characters"), "/characters#characters");
    for (const bad of ["//evil.com", "https://evil.com", "/\\evil.com", "/api/me", "evil.com", "/a b", null]) {
        assert.equal(safeReturn(bad), null, String(bad));
    }
});

void test("the first-character step goes back to the page asked for, else to the characters, the new one shown", () => {
    assert.equal(afterWelcome("/play/web?world=1", "Fresh One"), "/play/web?world=1");
    assert.equal(afterWelcome("/characters", "Fresh One"), "/characters?new=Fresh%20One");
    assert.equal(afterWelcome(null, "Fresh"), "/characters?new=Fresh");
});

void test("the next account's wait is rounded up, in its largest unit, and none once one can be made", () => {
    assert.equal(nextAccount(0, NOW), null);
    assert.equal(nextAccount(NOW, NOW), null);
    assert.equal(nextAccount(NOW + 1, NOW), "Next in 1 min");
    assert.equal(nextAccount(NOW + 8 * 60_000 + 1, NOW), "Next in 9 min");
    assert.equal(nextAccount(NOW + 60 * 60_000, NOW), "Next in 1 h");
    assert.equal(nextAccount(NOW + 90 * 60_000, NOW), "Next in 2 h");
    assert.equal(nextAccount(NOW + 30 * 3_600_000, NOW), "Next in 2 d");
});

void test("a hiscores table's address names it: the skill's or NPC's name, the older t= still read", () => {
    const npcs = [
        {id: 254, name: "Ice Queen"},
        {id: 477, name: "King Black Dragon"},
    ];
    const of = (s: string) => hiscoreTableOf(new URLSearchParams(s), npcs);
    assert.equal(of("skill=ranged"), "skill:4");
    assert.equal(of("skill=fighting"), "skill:3");
    assert.equal(of("skill=Runecrafting"), "skill:18");
    assert.equal(of("npc=Ice_Queen"), "npc:254");
    assert.equal(of("npc=ice_queen"), "npc:254");
    assert.equal(of("npc=all"), "npcs");
    assert.equal(of("t=skill:10"), "skill:10");
    assert.equal(of("skill=nonsense"), "overall");
    assert.equal(of(""), "overall");
    assert.deepEqual(hiscoreTableParam("skill:4", npcs), ["skill", "ranged"]);
    assert.deepEqual(hiscoreTableParam("skill:3", npcs), ["skill", "fighting"]);
    assert.deepEqual(hiscoreTableParam("npc:477", npcs), ["npc", "King_Black_Dragon"]);
    assert.deepEqual(hiscoreTableParam("npcs", npcs), ["npc", "all"]);
    assert.equal(hiscoreTableParam("overall", npcs), null);
    for (const t of ["skill:4", "skill:3", "skill:18", "npc:254", "npc:477", "npcs"]) {
        const p = hiscoreTableParam(t, npcs);
        assert.ok(p);
        assert.equal(hiscoreTableOf(new URLSearchParams([p]), npcs), t, t);
    }
});

void test("a session's last use and its browser read as the Sessions card shows them", () => {
    const now = 1_000_000_000;
    assert.equal(sinceUse(now - 30_000, now), "now");
    assert.equal(sinceUse(now - 5 * 60_000, now), "5 min");
    assert.equal(sinceUse(now - 2 * 3_600_000, now), "2 h");
    assert.equal(sinceUse(now - 26 * 3_600_000, now), "1 d");
    assert.equal(browserName("Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0"), "Firefox");
    assert.equal(
        browserName("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36"),
        "Chrome",
    );
    assert.equal(
        browserName("Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0"),
        "Edge",
    );
    assert.equal(
        browserName("Mozilla/5.0 (iPhone) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/604.1"),
        "Safari",
    );
    assert.equal(browserName("curl/8.0"), "Browser");
});

void test("a code pasted or typed loosely is its eight characters in capitals", () => {
    assert.deepEqual(codeChars("tkpp-zrts"), ["T", "K", "P", "P", "Z", "R", "T", "S"]);
    assert.deepEqual(codeChars(" TKPP ZRTS "), ["T", "K", "P", "P", "Z", "R", "T", "S"]);
    assert.deepEqual(codeChars("k"), ["K"]);
    assert.deepEqual(codeChars("– "), []);
});

void test("a resize's page: the one of the new size holding the first row shown, the rest of the address kept", () => {
    assert.equal(repaged("/hiscores/kimchi", "?skill=fishing&page=3", 21, 30), "/hiscores/kimchi?skill=fishing&page=2");
    assert.equal(repaged("/hiscores/kimchi", "?page=3", 30, 21), "/hiscores/kimchi?page=3", "row 61 on page 3 of 21");
    assert.equal(repaged("/hiscores/kimchi", "?page=2&name=wr", 21, 50), "/hiscores/kimchi?name=wr");
    assert.equal(repaged("/hiscores/kimchi", "", 21, 40), "/hiscores/kimchi");
    assert.equal(repaged("/hiscores/kimchi", "?page=x", 21, 40), "/hiscores/kimchi");
    for (const [from, to] of [
        [21, 37],
        [37, 21],
        [55, 100],
    ]) {
        for (let page = 1; page < 40; page++) {
            const next = Number(
                new URLSearchParams(repaged("/h", `?page=${page}`, from, to).split("?")[1]).get("page") ?? 1,
            );
            const first = (page - 1) * from + 1;
            assert.ok((next - 1) * to < first && first <= next * to, `row ${first} on page ${next} of ${to}`);
        }
    }
});

void test("a section's anchor is its heading's words, lower-cased and joined by dashes", () => {
    assert.equal(anchorOf("What custom content does Kimchi have?"), "what-custom-content-does-kimchi-have");
    assert.equal(anchorOf("Is it free?"), "is-it-free");
    assert.equal(anchorOf("How many characters can I play?"), "how-many-characters-can-i-play");
    assert.equal(anchorOf("  Global$ PM & more!  "), "global-pm-more");
});

void test("a link to a path of the site's opens in the page, any other in a new tab", () => {
    assert.deepEqual(linkAttrs("/faq#what-custom-content-does-kimchi-have"), {});
    assert.deepEqual(linkAttrs("https://rsc.vet/wiki/index.php/RSC_Cabbage#RSC_Coleslaw"), {
        target: "_blank",
        rel: "noopener noreferrer",
    });
});

void test("the auction house's listings: an item's name narrows them, a heading sorts them, the order listed breaking ties", () => {
    const names: Record<number, string> = {10: "Coins", 156: "Bronze Pickaxe", 87: "Bronze Axe"};
    const name = (item: number) => names[item] ?? "";
    const ls = [
        {handle: "a", item: 156, amount: 3, price: 100, seller: "Wren"},
        {handle: "b", item: 87, amount: 1, price: 40, seller: "ann"},
        {handle: "c", item: 156, amount: 1, price: 40, seller: "Bob"},
    ];
    const handles = (s: Parameters<typeof shownListings>[3], typed = "") =>
        shownListings(ls, name, typed, s).map((l) => l.handle);
    assert.deepEqual(handles(AUCTIONS_FIRST), ["b", "c", "a"]);
    assert.deepEqual(handles({by: "price", desc: true}), ["a", "b", "c"]);
    assert.deepEqual(handles({by: "each", desc: false}), ["a", "b", "c"]);
    assert.deepEqual(handles({by: "seller", desc: false}), ["b", "c", "a"]);
    assert.deepEqual(handles({by: "item", desc: false}), ["b", "a", "c"]);
    assert.deepEqual(handles(AUCTIONS_FIRST, " PICK"), ["c", "a"]);
    assert.equal(each({price: 100, amount: 3}), 33);
    assert.equal(each({price: 0, amount: 3}), 0);
});

void test("a realm card's map link opens the 3D map on its frame's world, floor and camera", () => {
    const href = cardMapHref({world: 1001, x: 120.5, z: 648.3, floor: 1, zoom: 24.2, yaw: 135, pitch: 55});
    assert.equal(href, "/map?world=1001&x=120.5&z=648.3&zoom=24.2&yaw=135&pitch=55&floor=floor1");
    const q = new URLSearchParams(
        cardMapHref({world: 2, x: 1, z: 2, floor: 3, zoom: 15.8, yaw: 0, pitch: 45}).split("?")[1],
    );
    assert.equal(q.get("floor"), "underground");
    assert.equal(q.has("tab"), false, "no tab: the map opens in 3D");
});
