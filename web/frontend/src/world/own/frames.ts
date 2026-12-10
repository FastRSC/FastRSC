/**
 * A tick's bytes cut into packets as the client's framing cuts them (the server's `Outbox.end`), before any ISAAC
 * encoding, so an ISAAC family's opcodes in the clear: the custom client's u16 counting itself, the opcode and the
 * payload; the authentic frames of 93 and up, a byte's length below 160 with the payload's last byte moved before the
 * opcode, two bytes from 160; and 38 and 69's u16 counting the opcode and the payload.
 */

export const FRAMES_CUSTOM = 0;
export const FRAMES_AUTHENTIC = 1;
export const FRAMES_U16 = 2;

export interface Packet {
    opcode: number;
    payload: Uint8Array;
}

/** The packets of `b` in `framing`; throws on bytes that do not frame. */
export function packets(b: Uint8Array, framing: number): Packet[] {
    const out: Packet[] = [];
    let at = 0;
    const need = (n: number) => {
        if (at + n > b.length) throw new Error("a frame past the tick's bytes");
    };
    while (at < b.length) {
        if (framing === FRAMES_CUSTOM || framing === FRAMES_U16) {
            need(3);
            const size = (b[at] << 8) | b[at + 1];
            const length = framing === FRAMES_CUSTOM ? size - 2 : size;
            if (length < 1) throw new Error(`a frame of ${size}`);
            need(2 + length);
            out.push({opcode: b[at + 2], payload: b.subarray(at + 3, at + 2 + length)});
            at += 2 + length;
        } else if (framing === FRAMES_AUTHENTIC) {
            need(2);
            const first = b[at];
            if (first >= 160) {
                const length = (first - 160) * 256 + b[at + 1];
                need(2 + length);
                out.push({opcode: b[at + 2], payload: b.subarray(at + 3, at + 2 + length)});
                at += 2 + length;
            } else if (first === 1) {
                out.push({opcode: b[at + 1], payload: new Uint8Array(0)});
                at += 2;
            } else {
                if (first === 0) throw new Error("a frame of 0");
                need(1 + first);
                const payload = new Uint8Array(first - 1);
                payload.set(b.subarray(at + 3, at + 1 + first));
                payload[first - 2] = b[at + 1];
                out.push({opcode: b[at + 2], payload});
                at += 1 + first;
            }
        } else {
            throw new Error(`no framing ${framing}`);
        }
    }
    return out;
}
