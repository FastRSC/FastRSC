// A Prettier plugin for the bot scripts: `return a() ?? b() ?? c();` is printed one call a line, however short, as
// Prettier prints such a chain when it is too long. The repository's .prettierrc loads it for the scripts and the lab
// editor's Format passes it to Prettier's standalone build, so the two print alike.

import type {AstPath, Doc, Plugin, Printer} from "prettier";
import {builders} from "prettier/doc";
import {printers} from "prettier/plugins/estree";

interface Node {
    type: string;
    operator?: string;
    left?: Node;
    right?: Node;
}

/** The operands of the `??` chain `node`, left to right. */
function operands(node: Node): Node[] {
    const {left, right} = node;
    if (node.type !== "LogicalExpression" || node.operator !== "??" || !left || !right) return [node];
    return [...operands(left), right];
}

/** Whether `path` is a `return`'s `??` chain of calls only. */
function breaks(path: AstPath<Node>): boolean {
    const {node, parent, key} = path;
    return (
        parent?.type === "ReturnStatement" &&
        key === "argument" &&
        node.type === "LogicalExpression" &&
        node.operator === "??" &&
        operands(node).every((n) => n.type === "CallExpression")
    );
}

/** Whether `doc` is Prettier's `[ "", "??", line, right, suffix ]` joining one operand to the chain. */
function isLink(doc: Doc): doc is Doc[] {
    if (!Array.isArray(doc) || doc[1] !== "??") return false;
    const l = doc[2];
    return typeof l === "object" && !Array.isArray(l) && l.type === "line" && !l.hard && !l.soft;
}

/** `link` with a hard line after its `??`. */
const hard = (link: Doc[]): Doc[] => [link[0], link[1], builders.hardline, ...link.slice(3)];

/**
 * Prettier's chain `doc` with every operand on its own line. A `return`'s chain is `group(parts)`, the parts the first
 * operand then, for each other one, `" "` and its link, the link grouped when the chain has two operands. Only those
 * links change, not the operands within them.
 */
function broken(doc: Doc): Doc {
    if (typeof doc !== "object" || Array.isArray(doc) || doc.type !== "group" || !Array.isArray(doc.contents)) {
        return doc;
    }
    const parts = doc.contents.map((part) => {
        if (isLink(part)) return hard(part);
        if (typeof part === "object" && !Array.isArray(part) && part.type === "group" && isLink(part.contents)) {
            return {...part, contents: hard(part.contents)};
        }
        return part;
    });
    return {...doc, contents: parts};
}

const estree = printers.estree as Printer<Node>;

export const chains: Plugin<Node> = {
    printers: {
        estree: {
            ...estree,
            print(path, options, print, args) {
                const doc = estree.print(path, options, print, args);
                return breaks(path) ? broken(doc) : doc;
            },
        },
    },
};

export default chains;
