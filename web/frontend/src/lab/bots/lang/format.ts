// The editor's Format: the imports made what the script uses, then Prettier as the repository's own .prettierrc sets it.

import {fixImports, PRETTIER, type Export} from "./imports.ts";

/** `text` formatted; Prettier is fetched on the first use. Throws on a script Prettier cannot parse. */
export async function formatScript(text: string, exports: readonly Export[]): Promise<string> {
    const [{format}, typescript, estree] = await Promise.all([
        import("prettier/standalone"),
        import("prettier/plugins/typescript"),
        import("prettier/plugins/estree"),
    ]);
    return format(fixImports(text, exports), {...PRETTIER, parser: "typescript", plugins: [typescript, estree]});
}
