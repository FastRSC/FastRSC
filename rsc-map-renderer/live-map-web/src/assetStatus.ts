import {useSyncExternalStore} from "react";
import {reloadOnce} from "./pageReload";
import {REQUIRED_BAKE_VERSION, asset, fetchWorldMeshManifest} from "@rsc-map-renderer/world3d";

export interface AssetStatus {
    bakeVersion: number | null;
    required: number;
    waiting: boolean;
    gameFontReady: boolean;
}

const GAME_FONT_FAMILY = "RSC h12b";

const POLL_MS = 5000;

const initial: AssetStatus = {
    bakeVersion: null,
    required: REQUIRED_BAKE_VERSION,
    waiting: false,
    gameFontReady: false,
};

let started = false;
let current = initial;
const listeners = new Set<(s: AssetStatus) => void>();

function publish(next: AssetStatus): void {
    current = next;
    for (const l of listeners) l(next);
}

async function probe(): Promise<boolean> {
    const manifest = await fetchWorldMeshManifest();
    if (manifest.version < REQUIRED_BAKE_VERSION) {
        publish({
            ...initial,
            bakeVersion: manifest.version,
            waiting: true,
        });
        return false;
    }
    try {
        const face = new FontFace(
            GAME_FONT_FAMILY,
            `url(${asset("/api/world3d/font-h12b.ttf")}?v=${manifest.baked}) format("truetype")`,
        );
        await face.load();
        document.fonts.add(face);
        document.documentElement.classList.add("gamefont-ready");
        publish({
            ...initial,
            bakeVersion: manifest.version,
            gameFontReady: true,
        });
        return true;
    } catch {
        publish({
            ...initial,
            bakeVersion: manifest.version,
            waiting: true,
        });
        return false;
    }
}

function start(): void {
    if (started) return;
    started = true;
    probe()
        .then((ok) => {
            if (ok) return;
            const timer = window.setInterval(() => {
                probe()
                    .then((done) => {
                        if (!done) return;
                        window.clearInterval(timer);
                        reloadOnce(`assets ${current.bakeVersion ?? "?"}`);
                    })
                    .catch(() => undefined);
            }, POLL_MS);
        })
        .catch(() => publish(initial));
}

function subscribe(onChange: () => void): () => void {
    listeners.add(onChange);
    start();
    return () => {
        listeners.delete(onChange);
    };
}

const snapshot = (): AssetStatus => current;

export function useAssetStatus(): AssetStatus {
    return useSyncExternalStore(subscribe, snapshot);
}
