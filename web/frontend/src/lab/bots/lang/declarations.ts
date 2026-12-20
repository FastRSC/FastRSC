// The built-in declarations as an editor of one realm's scripts shows them: two packages, @fastrsc/radium, what Radium
// has and Kimchi too, and @fastrsc/kimchi, what Kimchi adds to it, each a folder of files. A script is checked with
// both, as a script of both realms names Kimchi's behind a test of bot.realm; on Radium, what only Kimchi has is struck
// through.

import type {Realm} from "./api.ts";

/** A declaration file, by its path beside the others. */
export interface Declared {
    path: string;
    text: string;
}

/** How the declarations mark what only Kimchi has. */
const KIMCHI_ONLY = "/** Kimchi only:";

/** `text` as `realm`'s editor shows it: on Radium, what only Kimchi has deprecated. */
export function narrowed(text: string, realm: Realm): string {
    return realm === "radium" ? text.replaceAll(KIMCHI_ONLY, "/** @deprecated Kimchi only:") : text;
}

/** The package a declaration file is in: Kimchi's additions, kimchi.d.ts and the defs it adds; the rest Radium's. */
export const packageOf = (path: string): Realm =>
    path === "kimchi.d.ts" || path.startsWith("defs/kimchi/") ? "kimchi" : "radium";

/** A declaration file's path in its package: Kimchi's defs in its own defs/, as Radium's are in its. */
export const pathInPackage = (path: string): string => path.replace(/^defs\/kimchi\//, "defs/");

/** A package's file as the editor names it: `@fastrsc/radium/bot.d.ts`. */
export const packageFile = (path: string): string => `@fastrsc/${packageOf(path)}/${pathInPackage(path)}`;

/**
 * A file's text as `realm`'s editor shows it, without the references from one file to the others: every package file
 * is the editor's already, and a reference's path is the scripts folder's, not the package's.
 */
export const shownText = (text: string, realm: Realm): string =>
    narrowed(text, realm).replace(/(?:^\/\/\/ <reference path="[^"]*" \/>\n)+\n?/gm, "");
