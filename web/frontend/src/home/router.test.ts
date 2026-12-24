import assert from "node:assert/strict";
import {test} from "node:test";
import {parse} from "./router.ts";

void test("the page's routes, as the website serves them, and home for any other path", () => {
    assert.deepEqual(parse("/"), {page: "home"});
    assert.deepEqual(parse("/worlds/radium"), {page: "worlds", realm: "radium"});
    assert.deepEqual(parse("/worlds"), {page: "lastWorlds"});
    assert.deepEqual(parse("/play/1001"), {page: "play", world: 1001});
    assert.deepEqual(parse("/play/web"), {page: "client"});
    assert.deepEqual(parse("/launcher"), {page: "home"});
    assert.deepEqual(parse("/link"), {page: "link"});
    assert.deepEqual(parse("/play/web/"), {page: "client"});
    assert.deepEqual(parse("/play/web/frame"), {page: "home"});
    assert.deepEqual(parse("/characters"), {page: "characters", realm: null, name: null});
    assert.deepEqual(parse("/characters/kimchi/Big%20Wren"), {page: "characters", realm: "kimchi", name: "Big Wren"});
    assert.deepEqual(parse("/characters/42"), {page: "characters", realm: null, name: null});
    assert.deepEqual(parse("/account"), {page: "account"});
    assert.deepEqual(parse("/login"), {page: "login"});
    assert.deepEqual(parse("/hiscores"), {page: "hiscores", realm: null});
    assert.deepEqual(parse("/hiscores/radium"), {page: "hiscores", realm: "radium"});
    assert.deepEqual(parse("/hiscores/kimchi/O%20N%20I%20O%20N"), {page: "player", realm: "kimchi", name: "O N I O N"});
    assert.deepEqual(parse("/hiscores/kimchi/Wren/"), {page: "player", realm: "kimchi", name: "Wren"});
    assert.deepEqual(parse("/hiscores/kimchi/Wren/x"), {page: "home"});
    assert.deepEqual(parse("/auctions"), {page: "auctions", realm: null});
    assert.deepEqual(parse("/auctions/kimchi/"), {page: "auctions", realm: "kimchi"});
    assert.deepEqual(parse("/auctions/kimchi/x"), {page: "home"});
    assert.deepEqual(parse("/news"), {page: "news"});
    assert.deepEqual(parse("/welcome"), {page: "welcome"});
    assert.deepEqual(parse("/faq"), {page: "info", path: "/faq"});
    assert.deepEqual(parse("/bots"), {page: "bots", realm: null});
    assert.deepEqual(parse("/bots/"), {page: "bots", realm: null});
    assert.deepEqual(parse("/bots/kimchi"), {page: "bots", realm: "kimchi"});
    assert.deepEqual(parse("/bots/kimchi/Big%20Wren"), {page: "bot", realm: "kimchi", name: "Big Wren"});
    assert.deepEqual(parse("/bots/memory/kimchi"), {page: "memory", realm: "kimchi"});
    assert.deepEqual(parse("/bots/memory"), {page: "memory", realm: null});
    assert.deepEqual(parse("/bots/kimchi/Wren/x"), {page: "home"});
    assert.deepEqual(parse("/rules"), {page: "info", path: "/rules"});
    assert.deepEqual(parse("/staff"), {page: "staff", staff: {view: "characters"}});
    assert.deepEqual(parse("/staff/"), {page: "staff", staff: {view: "characters"}});
    assert.deepEqual(parse("/staff/p/Cobble%20Stone"), {
        page: "staff",
        staff: {view: "player", account: "Cobble Stone"},
    });
    assert.deepEqual(parse("/staff/u/k3v9q2xa"), {page: "staff", staff: {view: "user", user: "k3v9q2xa"}});
    assert.deepEqual(parse("/staff/u/x%20y"), {page: "home"});
    assert.deepEqual(parse("/staff/characters"), {page: "staff", staff: {view: "characters"}});
    assert.deepEqual(parse("/staff/logins/"), {page: "staff", staff: {view: "logins"}});
    assert.deepEqual(parse("/staff/audit"), {page: "staff", staff: {view: "audit"}});
    assert.deepEqual(parse("/staff/ips"), {page: "staff", staff: {view: "ips"}});
    assert.deepEqual(parse("/staff/c/radium/Big%20Wren"), {
        page: "staff",
        staff: {view: "character", realm: "radium", name: "Big Wren"},
    });
    assert.deepEqual(parse("/staff/c/radium"), {page: "home"});
    assert.deepEqual(parse("/staffing"), {page: "home"});
    assert.deepEqual(parse("/staff/elsewhere"), {page: "home"});
    assert.deepEqual(parse("/how-to-play"), {page: "home"});
    assert.deepEqual(parse("/nowhere"), {page: "home"});
});
