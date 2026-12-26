// The lab's examples as the bots' pages offer them: their paths, those of the files the website ships as its examples
// (web/build.gradle.kts, processResources), which an assign of one is compiled from.

const FILES = Object.keys(import.meta.glob<string>("../../lab/bots/scripts/*.ts", {query: "?raw", import: "default"}));

const pathOf = (file: string) => `examples/${file.slice(file.lastIndexOf("/") + 1)}`;

/** The examples' paths, `examples/fighter.ts` and so on, by name. */
export const EXAMPLE_PATHS: readonly string[] = FILES.filter(
    (file) => !file.endsWith(".d.ts") && !file.endsWith("/library.ts"),
)
    .map(pathOf)
    .sort();
