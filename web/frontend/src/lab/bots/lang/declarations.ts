// The built-in declarations as an editor of one realm's scripts shows them: both realms' names, every script's, with
// those of a realm the editor's is not struck through, so a script sees what stops its bot there before it runs.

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

/** The files as `realm`'s editor shows them. */
export const narrowedFiles = (files: readonly Declared[], realm: Realm): Declared[] =>
    files.map((f) => ({path: f.path, text: narrowed(f.text, realm)}));

/** A file beside the script in the editor: its model's name, its tab's label, and whether it has a tab. */
export interface CodeFile {
    name: string;
    label: string;
    text: string;
    tab: boolean;
}

const REALM_NAMES: Record<Realm, string> = {radium: "Radium", kimchi: "Kimchi"};

/**
 * The files beside a script in `realm`'s editor: the API, first of `api`, with a tab named for the realm; the library,
 * with its own; and the rest of the API's, which a ctrl-click opens.
 */
export function codeFiles(api: readonly Declared[], library: CodeFile, realm: Realm): CodeFile[] {
    return [
        ...narrowedFiles(api, realm).map((f, i) => ({
            name: f.path,
            label: i === 0 ? `${REALM_NAMES[realm]} API` : (f.path.split("/").at(-1) ?? f.path),
            text: f.text,
            tab: i === 0,
        })),
        library,
    ].sort((a, b) => Number(b.tab) - Number(a.tab));
}
