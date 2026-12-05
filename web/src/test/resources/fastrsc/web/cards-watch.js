// Watches the page's 3D cards from the next paint on, into window.__cards: each fade in (its realm, the paint it began
// on, its frame, the wall clock, whether its image had loaded), and every fault: an image put in a slot that is seen,
// the background showing through a card (a slot without a loaded image counts as unseen), a fade that goes back or
// jumps more than half its way in one paint.
(() => {
    const c = (window.__cards = {paint: 0, flips: [], faults: []});
    const fault = (f) => {
        if (c.faults.length < 50) c.faults.push({...f, paint: c.paint, at: Date.now()});
    };
    const realmOf = (el) => el.closest("[data-realm]")?.dataset.realm ?? "login";
    const loaded = (slot) => {
        const i = slot.querySelector("img");
        return !!i && i.complete && i.naturalWidth > 0;
    };
    const watched = new WeakSet();
    const watch = () => {
        for (const rv of document.querySelectorAll(".rv")) {
            if (watched.has(rv)) continue;
            watched.add(rv);
            const realm = realmOf(rv);
            new MutationObserver((ms) => {
                for (const m of ms) {
                    const t = m.target;
                    if (m.type === "childList" || m.attributeName === "src") {
                        const slot = t.closest(".rv3-shot");
                        const seen = slot ? Number(getComputedStyle(slot).opacity) : 0;
                        if (seen > 0) fault({realm, kind: "image changed while seen", seen});
                    } else if (t.classList.contains("on") && !(m.oldValue || "").split(" ").includes("on")) {
                        const frame = Number((rv.dataset.frame || "").match(/(\d+)\.jpg$/)?.[1]);
                        c.flips.push({realm, paint: c.paint, frame, at: Date.now(), loaded: loaded(t)});
                        if (!loaded(t)) fault({realm, kind: "faded in before loaded"});
                    }
                }
            }).observe(rv, {
                subtree: true,
                childList: true,
                attributes: true,
                attributeFilter: ["src", "class"],
                attributeOldValue: true,
            });
        }
    };
    const last = new Map();
    const tick = () => {
        c.paint++;
        watch();
        for (const rv of document.querySelectorAll(".rv[data-frame]")) {
            const realm = realmOf(rv);
            const shots = [...rv.querySelectorAll(".rv3-shot")];
            const ops = shots.map((s) => (loaded(s) ? Number(getComputedStyle(s).opacity) : 0));
            const cover = 1 - ops.reduce((a, o) => a * (1 - o), 1);
            if (cover < 0.999) fault({realm, kind: "background showing", cover});
            const top = shots.findIndex((s) => s.classList.contains("on"));
            const was = last.get(rv);
            if (was && was.top === top && top >= 0) {
                const d = ops[top] - was.op;
                if (d < -0.01) fault({realm, kind: "fade went back", d});
                if (d > 0.5) fault({realm, kind: "cut", d});
            }
            last.set(rv, {top, op: top >= 0 ? ops[top] : 0});
        }
        requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
})();
