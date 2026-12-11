/**
 * A map link's wire (docs/2026-11-24-world-map.md §7.1): the bot transport's framing, the preamble `F R B T 2` and then
 * frames of `uv head`, `uv length` and the payload, a control frame's head its type doubled and one added. Numbers are
 * unsigned LEB128 (`uv`), strings a `uv` length and their UTF-8.
 */

export const PREAMBLE = new Uint8Array([0x46, 0x52, 0x42, 0x54, 2]);
export const SUBPROTOCOL = "fastrsc-map.1";
export const CLIENT = "fastrsc-map";

export const HELLO = 0;
export const WELCOME = 1;
export const PING = 7;
export const PONG = 8;
export const ERROR = 9;
export const WATCH = 16;
export const MAP = 17;
export const MSG = 18;
export const INTEREST = 19;
export const OWN = 20;
export const TOKEN = 21;
export const CONTROL = 22;
export const COMMAND = 23;
export const CONTROLLED = 24;

/** A MAP frame's kinds: a world frame, and an event. */
export const MAP_FRAME = 0;
export const MAP_EVENT = 1;

/** ERROR's code for a token refused or lapsed: the page asks the website for another. */
export const SESSION_REJECTED = 11;

const UTF8_OUT = new TextEncoder();
const UTF8_IN = new TextDecoder();

/** A growable buffer frames are written into. */
export class Out {
    private buf = new Uint8Array(64);
    size = 0;

    private room(n: number): void {
        if (this.size + n <= this.buf.length) return;
        const next = new Uint8Array(Math.max(this.buf.length * 2, this.size + n));
        next.set(this.buf.subarray(0, this.size));
        this.buf = next;
    }

    uv(v: number): this {
        this.room(10);
        while (v >= 0x80) {
            this.buf[this.size++] = (v % 0x80) | 0x80;
            v = Math.floor(v / 0x80);
        }
        this.buf[this.size++] = v;
        return this;
    }

    raw(b: Uint8Array): this {
        this.room(b.length);
        this.buf.set(b, this.size);
        this.size += b.length;
        return this;
    }

    str(s: string): this {
        const b = UTF8_OUT.encode(s);
        return this.uv(b.length).raw(b);
    }

    bytes(): Uint8Array {
        return this.buf.slice(0, this.size);
    }
}

/** A control frame of `type`, its payload `body`'s bytes. */
export function control(type: number, body: Out | Uint8Array = new Uint8Array(0)): Uint8Array {
    const payload = body instanceof Out ? body.bytes() : body;
    return new Out()
        .uv(type * 2 + 1)
        .uv(payload.length)
        .raw(payload)
        .bytes();
}

export const hello = (token: string): Uint8Array => control(HELLO, new Out().str(CLIENT).str(token).uv(0));
export const watch = (world: number): Uint8Array => control(WATCH, new Out().uv(world));
export const msg = (m: object): Uint8Array => control(MSG, UTF8_OUT.encode(JSON.stringify(m)));
export const renew = (token: string): Uint8Array => control(TOKEN, new Out().str(token));
export const ping = (n: number): Uint8Array => control(PING, new Out().uv(n));

/** CONTROL (§7.8): control `name` on `world` as the link's control `id`. */
export const controlFrame = (id: number, world: number, name: string): Uint8Array =>
    control(CONTROL, new Out().uv(id).uv(world).str(name));

/** COMMAND: the custom client's packets for the link's control `id`, framed as a bot channel's DATA carries them. */
export const commandFrame = (id: number, packets: Uint8Array): Uint8Array =>
    control(COMMAND, new Out().uv(id).raw(packets));

/** CONTROLLED: a control's state, 0 granted, 1 refused, 2 ended, and its code (the login's answer, or why it ended). */
export function readControlled(payload: Uint8Array): {id: number; state: number; code: number} {
    const i = new In(payload);
    return {id: i.uv(), state: i.u8(), code: i.u8()};
}

/** INTEREST: the names of the token's characters whose streams the page takes, each at its slot; "" keeps a slot free. */
export function interest(names: readonly string[]): Uint8Array {
    const o = new Out().uv(names.length);
    for (const n of names) o.str(n);
    return control(INTEREST, o);
}

/** A frame read: its head and payload. */
export interface Frame {
    /** Its control type; null for a DATA frame, which no map link is sent. */
    type: number | null;
    payload: Uint8Array;
}

/** A frame's payload, read from its start. */
export class In {
    at = 0;
    readonly b: Uint8Array;

    constructor(b: Uint8Array) {
        this.b = b;
    }

    uv(): number {
        let v = 0;
        let scale = 1;
        for (;;) {
            if (this.at >= this.b.length) throw new Error("a frame ends inside a number");
            const c = this.b[this.at++];
            v += (c & 0x7f) * scale;
            if (c < 0x80) return v;
            scale *= 0x80;
            if (scale > 2 ** 56) throw new Error("a number past 56 bits");
        }
    }

    str(): string {
        const n = this.uv();
        if (this.at + n > this.b.length) throw new Error("a frame ends inside a string");
        const s = UTF8_IN.decode(this.b.subarray(this.at, this.at + n));
        this.at += n;
        return s;
    }

    u8(): number {
        if (this.at >= this.b.length) throw new Error("a frame ends early");
        return this.b[this.at++];
    }

    rest(): Uint8Array {
        const r = this.b.subarray(this.at);
        this.at = this.b.length;
        return r;
    }
}

/** The link's frames out of its WebSocket messages, which carry its byte stream however it is cut. */
export class FrameReader {
    private buf: Uint8Array = new Uint8Array(0);
    /** The largest frame taken. */
    static readonly MAX_FRAME = 64 << 20;

    /** The frames `chunk` completes, in order; the bytes after the last wait for the next. */
    push(chunk: Uint8Array): Frame[] {
        if (this.buf.length === 0) {
            this.buf = chunk;
        } else {
            const joined = new Uint8Array(this.buf.length + chunk.length);
            joined.set(this.buf);
            joined.set(chunk, this.buf.length);
            this.buf = joined;
        }
        const out: Frame[] = [];
        let at = 0;
        for (;;) {
            const head = varint(this.buf, at);
            if (head == null) break;
            const length = varint(this.buf, head.next);
            if (length == null) break;
            if (length.value > FrameReader.MAX_FRAME) throw new Error(`a frame of ${length.value} bytes`);
            const end = length.next + length.value;
            if (end > this.buf.length) break;
            out.push({
                type: head.value % 2 === 1 ? (head.value - 1) / 2 : null,
                payload: this.buf.slice(length.next, end),
            });
            at = end;
        }
        this.buf = at === 0 ? this.buf : this.buf.slice(at);
        return out;
    }
}

function varint(b: Uint8Array, at: number): {value: number; next: number} | null {
    let v = 0;
    let scale = 1;
    for (let i = at; i < b.length; i++) {
        const c = b[i];
        v += (c & 0x7f) * scale;
        if (c < 0x80) return {value: v, next: i + 1};
        scale *= 0x80;
        if (scale > 2 ** 56) throw new Error("a number past 56 bits");
    }
    return null;
}

/** WELCOME: the protocol, the realm, the JVM's worlds, and how often to PING and to send a fresh token, seconds. */
export interface Welcome {
    protocol: number;
    realm: string;
    worlds: number[];
    heartbeatS: number;
    renewS: number;
}

export function readWelcome(payload: Uint8Array): Welcome {
    const i = new In(payload);
    const protocol = i.uv();
    const realm = i.str();
    const worlds: number[] = [];
    for (let n = i.uv(); n > 0; n--) worlds.push(i.uv());
    return {protocol, realm, worlds, heartbeatS: i.uv(), renewS: i.uv()};
}

export function readError(payload: Uint8Array): {code: number; text: string} {
    const i = new In(payload);
    const code = i.uv();
    let text = "";
    try {
        text = i.str();
    } catch {
        // an ERROR with its code alone
    }
    return {code, text};
}

/** A MAP frame: a world frame's bytes, or an event's `{e, d}`. */
export type MapMessage = {kind: "frame"; bytes: Uint8Array} | {kind: "event"; e: string; d: unknown};

export function readMap(payload: Uint8Array): MapMessage | null {
    const i = new In(payload);
    const kind = i.u8();
    const rest = i.rest();
    if (kind === MAP_FRAME) return {kind: "frame", bytes: rest};
    if (kind === MAP_EVENT) {
        const m = JSON.parse(UTF8_IN.decode(rest)) as {e: string; d: unknown};
        return {kind: "event", e: m.e, d: m.d};
    }
    return null;
}
