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
    assert.deepEqual(parse("/characters"), {page: "characters", id: null});
    assert.deepEqual(parse("/characters/42"), {page: "characters", id: 42});
    assert.deepEqual(parse("/account"), {page: "account"});
    assert.deepEqual(parse("/login"), {page: "login"});
    assert.deepEqual(parse("/hiscores"), {page: "hiscores", realm: null});
    assert.deepEqual(parse("/hiscores/radium"), {page: "hiscores", realm: "radium"});
    assert.deepEqual(parse("/news"), {page: "news"});
    assert.deepEqual(parse("/welcome"), {page: "welcome"});
    assert.deepEqual(parse("/faq"), {page: "info", path: "/faq"});
    assert.deepEqual(parse("/rules"), {page: "info", path: "/rules"});
    assert.deepEqual(parse("/staff"), {page: "staff", staff: {view: "search"}});
    assert.deepEqual(parse("/staff/"), {page: "staff", staff: {view: "search"}});
    assert.deepEqual(parse("/staff/p/Cobble%20Stone"), {
        page: "staff",
        staff: {view: "player", account: "Cobble Stone"},
    });
    assert.deepEqual(parse("/staff/u/12"), {page: "staff", staff: {view: "user", id: 12}});
    assert.deepEqual(parse("/staff/u/x"), {page: "home"});
    assert.deepEqual(parse("/staff/audit"), {page: "staff", staff: {view: "audit"}});
    assert.deepEqual(parse("/staff/ips"), {page: "staff", staff: {view: "ips"}});
    assert.deepEqual(parse("/staffing"), {page: "home"});
    assert.deepEqual(parse("/staff/elsewhere"), {page: "home"});
    assert.deepEqual(parse("/how-to-play"), {page: "home"});
    assert.deepEqual(parse("/nowhere"), {page: "home"});
});
