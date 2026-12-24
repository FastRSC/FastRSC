// The paths a folder of bot files holds, the same in the page and in `fastrsc run`'s server: relative to the folder,
// with no leading slash.

/** A path within a folder: segments of letters, digits, `.`, `_`, `-`, brackets and spaces, none hidden, no `..`. */
export function isPath(path: string): boolean {
    return (
        path.length > 0 &&
        path.length <= 512 &&
        path
            .split("/")
            .every((s) => /^[\w\- .()]+$/.test(s) && !s.startsWith(".") && !s.endsWith(" ") && s !== "node_modules")
    );
}

/** A file the lab keeps: TypeScript, declarations aside. */
export const isFile = (path: string) => isPath(path) && path.endsWith(".ts") && !path.endsWith(".d.ts");
