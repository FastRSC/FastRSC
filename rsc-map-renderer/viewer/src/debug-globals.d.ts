/** Handles the viewer leaves on `window` for the devtools console and page-driving tests; written only. */
interface Window {
    __npcDbgMat?: unknown;
    __npcSprites?: unknown;
    __playerSprites?: unknown;
    __projectiles?: unknown;
    __w3d?: unknown;
    /** When the 3D view first showed its world, in ms since the page started. */
    __mapReady?: number;
    __mapPlaces?: unknown;
    __mapTickTimes?: unknown;
    __mapBust?: unknown;
    /** How many times the 3D view has shown a full frame after building it unseen. */
    __mapPresented?: number;
    __w3dStats?: unknown;
    __w3dGate?: string[];
    __w3dGateLog?: {t: number; missing: string[]; done: number}[];
    __mapPresentedAt?: number;
    __pickDebug?: unknown;
    __w3dPivot?: unknown;
    __w3dResolve?: unknown;
    /** Each entity of the 3D view, by key, and its box on the page that hovers it: its middle and half-axes. */
    __w3dFigures?: () => {key: string; x: number; y: number; rx: number; ry: number}[];
    __w3dAnim?: unknown;
    __w3dSel?: unknown;
    __w3dGround?: unknown;
    __mapPortrait?: (source: import("./portraits").PortraitSource, box?: number) => Promise<string | null>;
    __w3dHoverTile?: () => string;
    /** The transport dots the 3D view draws now, those of them ringed, by id, and where one is on the view now. */
    __w3dTransports?: {dots: string[]; ringed: string[]; at: (id: string) => {x: number; y: number} | null};
    /** The transport dots the 2D map draws now, and those of them ringed, by id. */
    __map2dTransports?: {dots: string[]; ringed: string[]};
    __w3dTerrainTile?: (x: number, y: number) => {x: number; z: number} | null;
    __w3dWindmills?: unknown;
    __w3dPlanes?: unknown;
    __w3dDraws?: () => Record<string, number>;
    __w3dMem?: () => Record<string, number>;
}
