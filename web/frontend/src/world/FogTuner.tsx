import {useEffect} from "react";
import {flashAt, FOG_DEFAULTS, FOG_MAX_LAYERS, type FogLook, Icon, setFogLook} from "@rsc-map-renderer/world3d";
import {useFogLook} from "@rsc-map-renderer/livemap";

const STORE_KEY = "fog-tune";

/** Whether the URL asks for the tuner (`?fog-tune`) where it may show: a staff session's page, or one served locally. */
export function fogTunerWanted(staff: boolean): boolean {
    if (!new URLSearchParams(location.search).has("fog-tune")) return false;
    const host = location.hostname;
    return staff || host === "localhost" || host === "127.0.0.1" || host === "[::1]" || host.endsWith(".localhost");
}

function stored(): Partial<FogLook> | null {
    try {
        const raw = localStorage.getItem(STORE_KEY);
        return raw ? (JSON.parse(raw) as Partial<FogLook>) : null;
    } catch {
        return null;
    }
}

function store(look: FogLook | null): void {
    try {
        if (look) localStorage.setItem(STORE_KEY, JSON.stringify(look));
        else localStorage.removeItem(STORE_KEY);
    } catch {
        // Kept for this page alone.
    }
}

/** The look as `fog.ts`'s {@code FOG_DEFAULTS}, to paste over them. */
function asConstants(look: FogLook): string {
    const n = (v: number) => String(Math.round(v * 1000) / 1000);
    const rows = (Object.keys(FOG_DEFAULTS) as (keyof FogLook)[]).map((k) =>
        k === "color" ? `    color: "${look.color}",` : `    ${k}: ${n(look[k])},`,
    );
    return ["export const FOG_DEFAULTS: Readonly<FogLook> = Object.freeze({", ...rows, "});"].join("\n");
}

interface Slider {
    key: Exclude<keyof FogLook, "color">;
    label: string;
    min: number;
    max: number;
    step: number;
    unit?: string;
}

const SLIDERS: readonly Slider[] = [
    {key: "layers", label: "Layers", min: 1, max: FOG_MAX_LAYERS, step: 1},
    {
        key: "baseHeight",
        label: "Lowest",

        min: 0,
        max: 600,
        step: 5,
        unit: "u",
    },
    {key: "layerGap", label: "Gap", min: 0, max: 400, step: 5, unit: "u"},
    {key: "density", label: "Density", min: 0, max: 1, step: 0.01},
    {key: "coverage", label: "Coverage", min: 0, max: 1, step: 0.01},
    {key: "softness", label: "Softness", min: 0, max: 0.5, step: 0.01},
    {key: "scale", label: "Scale", min: 8, max: 160, step: 1, unit: "t"},
    {
        key: "drift",
        label: "Drift",

        min: 0,
        max: 3,
        step: 0.05,
        unit: "t/s",
    },
    {
        key: "light",
        label: "Light",

        min: 0,
        max: 1,
        step: 0.01,
    },
    {
        key: "shadow",
        label: "Shadow",

        min: 0,
        max: 1,
        step: 0.01,
    },
    {
        key: "partTiles",
        label: "Parting",

        min: 0,
        max: 24,
        step: 0.5,
        unit: "t",
    },
    {
        key: "partSoftTiles",
        label: "Parting edge",

        min: 0.5,
        max: 32,
        step: 0.5,
        unit: "t",
    },
    {
        key: "depthSoft",
        label: "Blend",

        min: 1,
        max: 400,
        step: 5,
        unit: "u",
    },
    {key: "lineOpacity", label: "Level lines", min: 0, max: 1, step: 0.01},
];

/**
 * A panel of the fog's look ({@link setFogLook}): its colour and sliders that change both views at once, kept in this
 * browser across reloads; Copy gives the values as `fog.ts`'s defaults, Reset goes back to them.
 */
export function FogTuner({onClose}: {onClose: () => void}) {
    const look = useFogLook();
    useEffect(() => {
        const s = stored();
        if (s) setFogLook(s);
    }, []);
    const set = (next: Partial<FogLook>) => {
        setFogLook(next);
        store({...look, ...next});
    };
    const fmt = (s: Slider, v: number) => v.toFixed(s.step >= 1 ? 0 : s.step >= 0.1 ? 1 : 2);
    return (
        <section className="panel surface fog-tune" role="dialog" aria-label="Fog" data-control="fog-tune">
            <div className="panel-head">
                <h2>Fog</h2>
                <button type="button" className="btn ghost icon" aria-label="close" onClick={onClose}>
                    <Icon name="x" />
                </button>
            </div>
            <div className="panel-body fog-tune-body">
                <label className="fog-tune-row">
                    <span>Colour</span>
                    <input type="color" value={look.color} onChange={(e) => set({color: e.target.value})} />
                    <span className="mono fog-tune-value">{look.color}</span>
                </label>
                {SLIDERS.map((s) => (
                    <label key={s.key} className="fog-tune-row">
                        <span>{s.label}</span>
                        <input
                            type="range"
                            min={s.min}
                            max={s.max}
                            step={s.step}
                            value={look[s.key]}
                            onChange={(e) => set({[s.key]: Number(e.target.value)})}
                        />
                        <span className="fog-tune-value">
                            <span className="mono">{fmt(s, look[s.key])}</span>
                            {s.unit && <span className="unit">{s.unit}</span>}
                        </span>
                    </label>
                ))}
            </div>
            <div className="panel-foot fog-tune-foot">
                <button
                    type="button"
                    className="btn"
                    onClick={(e) => {
                        const at = e.currentTarget;
                        void navigator.clipboard.writeText(asConstants(look)).then(
                            () => flashAt(at),
                            () => flashAt(at, "Copy failed"),
                        );
                    }}
                >
                    Copy values
                </button>
                <button
                    type="button"
                    className="btn ghost"
                    onClick={() => {
                        setFogLook(null);
                        store(null);
                    }}
                >
                    Reset
                </button>
            </div>
        </section>
    );
}
