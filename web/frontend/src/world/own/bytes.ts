/** Readers of a game client's bytes as the server writes them, big-endian, and of the seed's varints. */

const UTF8 = new TextDecoder();

export class Bytes {
    at: number;
    readonly end: number;
    readonly b: Uint8Array;

    constructor(b: Uint8Array, at = 0, end = b.length) {
        this.b = b;
        this.at = at;
        this.end = end;
    }

    left(): number {
        return this.end - this.at;
    }

    private need(n: number): void {
        if (this.at + n > this.end) throw new Error("a packet ends early");
    }

    u8(): number {
        this.need(1);
        return this.b[this.at++];
    }

    /** The next byte, not taken. */
    peek(): number {
        this.need(1);
        return this.b[this.at];
    }

    s8(): number {
        const v = this.u8();
        return v > 127 ? v - 256 : v;
    }

    u16(): number {
        this.need(2);
        const v = (this.b[this.at] << 8) | this.b[this.at + 1];
        this.at += 2;
        return v;
    }

    s16(): number {
        const v = this.u16();
        return v > 32767 ? v - 65536 : v;
    }

    i32(): number {
        this.need(4);
        const v =
            (this.b[this.at] << 24) | (this.b[this.at + 1] << 16) | (this.b[this.at + 2] << 8) | this.b[this.at + 3];
        this.at += 4;
        return v;
    }

    u64(): bigint {
        const hi = BigInt(this.i32() >>> 0);
        const lo = BigInt(this.i32() >>> 0);
        return (hi << 32n) | lo;
    }

    skip(n: number): void {
        this.need(n);
        this.at += n;
    }

    take(n: number): Uint8Array {
        this.need(n);
        const r = this.b.subarray(this.at, this.at + n);
        this.at += n;
        return r;
    }

    /** UTF-8 up to a byte `stop`, which is taken. */
    until(stop: number): string {
        const from = this.at;
        while (this.u8() !== stop) {
            // to the stop
        }
        return UTF8.decode(this.b.subarray(from, this.at - 1));
    }

    /** `writeString`: UTF-8 and a newline. */
    line(): string {
        return this.until(10);
    }

    /** `writeZeroQuoted`: a zero, UTF-8, a zero. */
    zeroQuoted(): string {
        if (this.u8() !== 0) throw new Error("a zero-quoted string without its zero");
        return this.until(0);
    }

    /** A byte's length, then that many bytes. */
    counted(): Uint8Array {
        return this.take(this.u8());
    }

    /** The seed's unsigned LEB128. */
    uv(): number {
        let v = 0;
        let scale = 1;
        for (;;) {
            const c = this.u8();
            v += (c & 0x7f) * scale;
            if (c < 0x80) return v;
            scale *= 0x80;
            if (scale > 2 ** 49) throw new Error("a number past 56 bits");
        }
    }

    /** The seed's zigzag varint. */
    zz(): number {
        const v = this.uv();
        return v % 2 === 0 ? v / 2 : -(v + 1) / 2;
    }

    /** The seed's string: a varint length and UTF-8. */
    str(): string {
        return UTF8.decode(this.take(this.uv()));
    }
}

/** A packet's bits, most significant first, from the reader's place on. */
export class Bits {
    private bit: number;
    private readonly b: Uint8Array;
    private readonly endBit: number;

    constructor(r: Bytes) {
        this.b = r.b;
        this.bit = r.at * 8;
        this.endBit = r.end * 8;
    }

    left(): number {
        return this.endBit - this.bit;
    }

    read(n: number): number {
        if (this.bit + n > this.endBit) throw new Error("a packet's bits end early");
        let v = 0;
        for (let i = 0; i < n; i++) {
            const at = this.bit + i;
            v = v * 2 + ((this.b[at >> 3] >> (7 - (at & 7))) & 1);
        }
        this.bit += n;
        return v;
    }
}
