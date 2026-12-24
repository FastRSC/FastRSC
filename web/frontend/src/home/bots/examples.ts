// The lab's examples as the bots' pages offer them: their paths at once, each text loaded when it is assigned.

const LOADERS = import.meta.glob<string>("../../lab/bots/scripts/*.ts", {query: "?raw", import: "default"});

const pathOf = (file: string) => `examples/${file.slice(file.lastIndexOf("/") + 1)}`;

const BY_PATH = new Map(
    Object.entries(LOADERS)
        .filter(([file]) => !file.endsWith(".d.ts") && !file.endsWith("/library.ts"))
        .map(([file, load]) => [pathOf(file), load] as const),
);

/** The examples' paths, `examples/fighter.ts` and so on, by name. */
export const EXAMPLE_PATHS: readonly string[] = [...BY_PATH.keys()].sort();

/** Whether `path` is one of the examples. */
export const isExamplePath = (path: string): boolean => BY_PATH.has(path);

/** The example's text; undefined for a path that is none. */
export async function exampleText(path: string): Promise<string | undefined> {
    const load = BY_PATH.get(path);
    return load ? await load() : undefined;
}
