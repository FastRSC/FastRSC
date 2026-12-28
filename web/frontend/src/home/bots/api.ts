import {noteAnswer} from "../../pageState";
import {ApiError, json} from "../api";

/** The hosted bots' routes (docs/hosted-engine.md §12, §10.1): the user's script files, bots and kept memory. */

export interface ScriptFile {
    path: string;
    version: number;
    bytes: number;
    updatedMs: number;
    /** The bot API version it is written against. */
    api: number;
    /** Why a migration could not rewrite it; "" for none. */
    stuck: string;
}

export interface ScriptList {
    files: ScriptFile[];
    bytes: number;
    fileMost: number;
    userMost: number;
    userFiles: number;
}

/** `parked`: a bot on the user's own machine waiting to log in again. */
export type BotState = "starting" | "running" | "parked" | "faulted" | "stopped";

export interface HostedBot {
    realm: string;
    character: string;
    world: number;
    entry: string;
    files: Record<string, number>;
    program: string;
    /** Wanted running. */
    running: boolean;
    generation: number;
    state: BotState;
    reason: string;
    stateMs: number;
    /** The bot API version its program is of. */
    api: number;
    /** Why its owner's latest version of its script does not run, as the website found it compiling it again; "" for none. */
    updateError: string;
    /** The status its script last set, as it stopped, its JSON (notes.ts `NoteStatus`, its lines' parts given); null for none. */
    lastStatus: string | null;
}

export interface HostedList {
    bots: HostedBot[];
    running: number;
}

export interface CompileError {
    file: string;
    at: number;
    end: number;
    message: string;
}

export const fetchScripts = () => json<ScriptList>("/api/me/scripts");
export const fetchHosted = () => json<HostedList>("/api/me/hosted");

const botPath = (realm: string, name: string) =>
    `/api/me/hosted/${encodeURIComponent(realm)}/${encodeURIComponent(name)}`;

/** An answer that carries more than its error's code: the whole body kept. */
export class BodyError extends ApiError {
    readonly body: Record<string, unknown>;

    constructor(status: number, code: string, message: string, body: Record<string, unknown>, retry: number | null) {
        super(status, code, message, retry);
        this.body = body;
    }
}

async function send<T>(method: string, path: string, body: unknown): Promise<T> {
    let r: Response;
    try {
        r = await fetch(path, {
            method,
            headers: {"Content-Type": "application/json", Accept: "application/json"},
            body: JSON.stringify(body),
        });
    } catch (e) {
        throw new ApiError(0, "unreachable", String(e));
    }
    noteAnswer(r);
    if (r.ok) return (await r.json()) as T;
    let b: Record<string, unknown> = {};
    try {
        b = (await r.json()) as Record<string, unknown>;
    } catch {
        // no body
    }
    const retry = Number(r.headers.get("Retry-After") ?? NaN);
    throw new BodyError(
        r.status,
        typeof b.error === "string" ? b.error : "",
        typeof b.message === "string" ? b.message : `${path} → ${r.status}`,
        b,
        Number.isFinite(retry) ? retry * 1000 : null,
    );
}

/** `entry` assigned on `world`: one of the user's files, or an example (`examples/…`), as the website ships it. */
export const assignBot = (realm: string, name: string, entry: string, world: number) =>
    send<HostedBot>("PUT", botPath(realm, name), {entry, world});
export const startBot = (realm: string, name: string) => send<HostedBot>("POST", `${botPath(realm, name)}/start`, {});
export const stopBot = (realm: string, name: string) => send<HostedBot>("POST", `${botPath(realm, name)}/stop`, {});
export const removeBot = (realm: string, name: string) => send<unknown>("POST", `${botPath(realm, name)}/remove`, {});

/** A compile's errors, as a 422 `compile` answer lists them; none for any other error. */
export function compileErrors(e: unknown): CompileError[] {
    if (!(e instanceof BodyError) || e.code !== "compile" || !Array.isArray(e.body.errors)) return [];
    return e.body.errors as CompileError[];
}

// ---- kept memory (§10.1) ----

export type StoreRef = {kind: "user"} | {kind: "world"; world: number} | {kind: "bot"; character: string};

/** A store as its row lists it: what it takes against its cap, as its page shows it, and when it was last saved. */
export type StoreListed = StoreRef & {kept: number; savedMs: number | null};

export interface StoreList {
    stores: StoreListed[];
    memoryMost: number;
    sharedMost: number;
    valueMost: number;
}

/** A node of a store's tree. */
export type MemNode =
    | {t: "undefined"}
    | {t: "null"}
    | {t: "bool"; v: boolean}
    | {t: "num"; v: number | "NaN" | "Infinity" | "-Infinity"}
    | {t: "text"; v: string}
    | {t: "def"; kind: string; id: number}
    | {t: "obj"; id?: number; items: [string, MemNode][]; sizes?: number[]}
    | {t: "list"; id: number; items: MemNode[]}
    | {t: "set"; id: number; items: MemNode[]}
    | {t: "map"; id: number; items: [MemNode, MemNode][]}
    | {t: "ref"; id: number}
    | {t: "deep"; id: number};

export interface StoreShown {
    version: string;
    live: boolean;
    kept: number;
    cap: number;
    tree: MemNode;
}

export type Step = {key: string} | {index: number} | {entry: MemNode};

export type MemEdit =
    {at: Step[]; set: MemNode} | {at: Step[]; delete: true} | {at: Step[]; add: MemNode} | {clear: true};

const memoryPath = (realm: string) => `/api/me/memory/${encodeURIComponent(realm)}`;

export const fetchStores = (realm: string) => json<StoreList>(memoryPath(realm));
export const readStore = (realm: string, store: StoreRef) =>
    send<StoreShown>("POST", `${memoryPath(realm)}/read`, {store});
export const editStore = (realm: string, store: StoreRef, edits: MemEdit[]) =>
    send<StoreShown>("POST", `${memoryPath(realm)}/edit`, {store, edits});
