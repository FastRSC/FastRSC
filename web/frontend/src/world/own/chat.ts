/**
 * The codes game clients are sent chat and names in, read as their clients read them: 115's word code in the client's
 * word list (data/words115.ts), the nibble code of 140 to 204 (the server's `ChatCompression`), 235's prefix cipher
 * (`ChatCipher`), and a username hash's base 37 (`Logins.usernameToHash`).
 */

import type {Bytes} from "./bytes.ts";
import {WORDS_115} from "./data/words115.ts";

/** 115's codes below 50: letters, digits and marks (the server's `Chat115.LETTERS`). */
const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 !?.,:;()-&*\\'";
const COLOURS = ["@red@", "@gre@", "@blu@", "@cya@", "@ran@", "@whi@", "@bla@", "@ora@", "@yel@", "@mag@"];

/**
 * 115's word code, as the server's `Chat115.decode` reads the same code (without the censor it puts a client's lines
 * through): below 50 a letter, digit or mark; 50 to 69 and a byte a word of the list and a space, 70 to 89 and a byte a
 * word alone, 90 to 254 one of the first 165 words and a space; 255 and a byte a colour, put first. A word past the list
 * is "eep!". Then cut to 80, lower-cased, a capital first and after each '.', '!' or '?'.
 */
export function decodeWords(data: Uint8Array, words: readonly string[] = WORDS_115): string {
    let text = "";
    let colour = "";
    const word = (i: number) => {
        const w = words.at(i);
        if (w === undefined || i < 0) throw new RangeError("a word past the list");
        return w;
    };
    try {
        for (let i = 0; i < data.length; i++) {
            const c = data[i];
            if (c < 50) {
                text += LETTERS[c];
            } else if (c < 70) {
                i++;
                if (i >= data.length) throw new RangeError("a word's code past the line");
                text += word((c - 50) * 256 + data[i]) + " ";
            } else if (c < 90) {
                i++;
                if (i >= data.length) throw new RangeError("a word's code past the line");
                text += word((c - 70) * 256 + data[i]);
            } else if (c < 255) {
                text += word(c - 90) + " ";
            } else {
                i++;
                if (i >= data.length) throw new RangeError("a colour past the line");
                colour = COLOURS[data[i]] ?? colour;
            }
        }
    } catch (e) {
        if (e instanceof RangeError) return "eep!";
        throw e;
    }
    const lower = text.slice(0, 80).toLowerCase();
    let out = colour;
    let capital = true;
    for (const c of lower) {
        if (capital && c >= "a" && c <= "z") {
            out += c.toUpperCase();
            capital = false;
        } else {
            out += c;
        }
        if (c === "." || c === "!" || c === "?") capital = true;
    }
    return out;
}

const NIBBLES = [
    " ",
    "e",
    "t",
    "a",
    "o",
    "i",
    "h",
    "n",
    "s",
    "r",
    "d",
    "l",
    "u",
    "m",
    "w",
    "c",
    "y",
    "f",
    "g",
    "p",
    "b",
    "v",
    "k",
    "x",
    "j",
    "q",
    "z",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    " ",
    "!",
    "?",
    ".",
    ",",
    ":",
    ";",
    "(",
    ")",
    "-",
    "&",
    "*",
    "\\",
    "'",
    "@",
    "#",
    "+",
    "=",
    "£",
    "$",
    "%",
    '"',
    "[",
    "]",
];

/** `ChatCompression.decompress`: the code, then '@' past the fifth character and '%' as spaces, sentences capitalised. */
export function decompress(data: Uint8Array): string {
    const out: string[] = [];
    let pending = -1;
    for (const c of data) {
        for (let shift = 4; shift >= 0; shift -= 4) {
            const nibble = (c >> shift) & 15;
            if (pending === -1) {
                if (nibble < 13) out.push(NIBBLES[nibble]);
                else pending = nibble;
            } else {
                out.push(NIBBLES[(pending << 4) + nibble - 195] ?? " ");
                pending = -1;
            }
        }
    }
    let capital = true;
    for (let i = 0; i < out.length; i++) {
        const c = out[i];
        if (i > 4 && c === "@") out[i] = " ";
        if (c === "%") out[i] = " ";
        if (capital && c >= "a" && c <= "z") {
            out[i] = out[i].toUpperCase();
            capital = false;
        }
        if (c === "." || c === "!") capital = true;
    }
    return out.join("");
}

/** `ChatCipher.INIT`: each byte's code length in bits. */
const INIT = [
    22, 22, 22, 22, 22, 22, 21, 22, 22, 20, 22, 22, 22, 21, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 3, 8, 22, 16, 22, 16, 17, 7, 13, 13, 13, 16, 7, 10, 6, 16, 10, 11, 12, 12, 12, 12, 13, 13, 14, 14, 11,
    14, 19, 15, 17, 8, 11, 9, 10, 10, 10, 10, 11, 10, 9, 7, 12, 11, 10, 10, 9, 10, 10, 12, 10, 9, 8, 12, 12, 9, 14, 8,
    12, 17, 16, 17, 22, 13, 21, 4, 7, 6, 5, 3, 6, 6, 5, 4, 10, 7, 5, 6, 4, 4, 6, 10, 5, 4, 4, 5, 7, 6, 10, 6, 10, 22,
    19, 22, 14, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22, 22,
    22, 22, 22, 22, 21, 22, 21, 22, 22, 22, 21, 22, 22,
];

/** `ChatCipher.SPECIAL`: bytes 128 to 159 as Windows-1252 shows them, "" for none. */
const SPECIAL = [
    "€",
    "",
    "‚",
    "ƒ",
    "„",
    "…",
    "†",
    "‡",
    "ˆ",
    "‰",
    "Š",
    "‹",
    "Œ",
    "",
    "Ž",
    "",
    "",
    "‘",
    "’",
    "“",
    "”",
    "•",
    "–",
    "—",
    "˜",
    "™",
    "š",
    "›",
    "œ",
    "",
    "ž",
    "Ÿ",
];

/** Each byte's code, left-aligned in 32 bits (`ChatCipher.BLOCKS`). */
const BLOCKS = new Int32Array(INIT.length);

/** The cipher's decoding tree, as `ChatCipher.build` makes it: a node's next on a 1 bit, a leaf the complement of its byte. */
const TREE = ((): Int32Array => {
    let dict = new Int32Array(8);
    const builder = new Int32Array(33);
    let temp = 0;
    for (let pos = 0; pos < INIT.length; pos++) {
        const len = INIT[pos];
        const selector = 1 << (32 - len);
        const value = builder[len];
        BLOCKS[pos] = value;
        let valueBit: number;
        if ((value & selector) === 0) {
            valueBit = value | selector;
            for (let c = len - 1; c > 0; c--) {
                const value2 = builder[c];
                if (value !== value2) break;
                const selector2 = 1 << (32 - c);
                if ((value2 & selector2) === 0) {
                    builder[c] = selector2 | value2;
                } else {
                    builder[c] = builder[c - 1];
                    break;
                }
            }
        } else {
            valueBit = builder[len - 1];
        }
        builder[len] = valueBit;
        for (let c = len + 1; c <= 32; c++) if (value === builder[c]) builder[c] = valueBit;
        let index = 0;
        for (let c = 0; c < len; c++) {
            const bit = (0x80000000 >>> c) | 0;
            if ((value & bit) === 0) {
                index++;
            } else {
                if (dict[index] === 0) dict[index] = temp;
                index = dict[index];
            }
            if (dict.length <= index) {
                const grown = new Int32Array(dict.length * 2);
                grown.set(dict);
                dict = grown;
            }
        }
        dict[index] = ~pos;
        if (index >= temp) temp = index + 1;
    }
    return dict;
})();

/** `ChatCipher.decode` from the reader's place: the smart count, then that many bytes deciphered; the reader past them. */
export function decipher(r: Bytes): string {
    const first = r.u8();
    const count = first < 128 ? first : ((first << 8) | r.u8()) - 32768;
    const out: number[] = [];
    let node = 0;
    while (out.length < count) {
        const b = r.u8();
        for (let bit = 7; bit >= 0 && out.length < count; bit--) {
            node = ((b >> bit) & 1) !== 0 ? TREE[node] : node + 1;
            const leaf = TREE[node];
            if (leaf < 0) {
                out.push(~leaf);
                node = 0;
            }
        }
    }
    let s = "";
    for (const c of out) {
        if (c === 0) continue;
        s += c >= 128 && c < 160 ? SPECIAL[c - 128] || "?" : String.fromCharCode(c);
    }
    return s;
}

/**
 * A character as the client's strings take it to a byte (RSBufferUtils.stringToBytes and putStringIntoBytes,
 * Client_Base orsc/buffers/RSBufferUtils.java:155-300): Latin-1 as itself, a Windows-1252 special as 128 on, anything
 * else, and the zero character, as '?'.
 */
export function clientByte(c: number): number {
    if ((c > 0 && c < 0x80) || (c >= 0xa0 && c <= 0xff)) return c;
    const special = SPECIAL.indexOf(String.fromCharCode(c));
    return special >= 0 ? 128 + special : 0x3f;
}

/**
 * RSBufferUtils.putEncryptedString (Client_Base orsc/buffers/RSBufferUtils.java:142-153): the smart count of characters,
 * then StringEncryption.encryptString's bits (orsc/buffers/StringEncryption.java:104-156), the server's
 * `ChatCipher.encode`.
 */
export function encipher(text: string): Uint8Array {
    const n = text.length;
    if (n >= 32768) throw new Error("a chat line past 32767 characters");
    const head = n < 128 ? [n] : [(n + 32768) >> 8, (n + 32768) & 0xff];
    const out: number[] = [];
    let enc = 0;
    let bitOff = 0;
    for (let i = 0; i < n; i++) {
        const ch = clientByte(text.charCodeAt(i));
        const block = BLOCKS[ch];
        const len = INIT[ch];
        let byteOff = bitOff >> 3;
        let shifter = bitOff & 7;
        enc &= -shifter >> 31;
        const last = byteOff + ((shifter + len - 1) >> 3);
        bitOff += len;
        shifter += 24;
        enc |= block >>> shifter;
        out[byteOff] = enc & 0xff;
        while (byteOff < last) {
            byteOff++;
            shifter -= 8;
            enc = shifter >= 0 ? block >>> shifter : block << -shifter;
            out[byteOff] = enc & 0xff;
        }
    }
    return Uint8Array.from([...head, ...out.slice(0, (bitOff + 7) >> 3)]);
}

const TEXT = new TextDecoder();

/**
 * A chat line in code `code` (the layout's: 1 a byte's length and the text, 2 the nibbles after their length, 3 115's
 * words after theirs, 4 the cipher), the reader past it.
 */
export function readChat(r: Bytes, code: number): string {
    switch (code) {
        case 1:
            return TEXT.decode(r.counted());
        case 2:
            // An odd count of nibbles ends in a pad, which reads as a space.
            return decompress(r.counted()).trimEnd();
        case 3:
            // A line ending in a word ends in its space.
            return decodeWords(r.counted()).trimEnd();
        case 4:
            return decipher(r);
        default:
            throw new Error(`no chat code ${code}`);
    }
}

/** The name a username hash stands for, base 37: a space, a to z, 0 to 9; each word capitalised as the clients show it. */
export function hashName(hash: bigint): string {
    let s = "";
    for (let h = hash; h > 0n; h /= 37n) {
        const d = Number(h % 37n);
        s = (d === 0 ? " " : d <= 26 ? String.fromCharCode(96 + d) : String.fromCharCode(48 + d - 27)) + s;
    }
    return s.replace(/(^|\s)([a-z])/g, (_, a: string, b: string) => a + b.toUpperCase());
}
