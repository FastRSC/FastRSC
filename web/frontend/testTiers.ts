// The unit tests (node --test) in two tiers, each its own Gradle task (build.gradle.kts):
// - world (:web:frontend:worldTest, the full check's): each test file that reads what only that task puts in target/,
//   the world's module, the lab bundles, walker files and placements, the walker and the hosted engine, itself or
//   through a module it loads (the lab's world, nodeWorld.ts), and the long runs of LONG;
// - unit (:web:frontend:test, the quick check's): the rest.
// A file's tier follows from what it imports, so a new test that boots the world is a world test as it is written.
// `node testTiers.ts unit|world` runs a tier's files, `node testTiers.ts unit|world list` lists them.
import {spawnSync} from "node:child_process";
import {existsSync, globSync, readFileSync} from "node:fs";
import {dirname, resolve} from "node:path";
import ts from "typescript";

/** What only the world tier's task puts in target/, as a module that reads it names it. */
const WORLD_FILES =
    /\btarget\/(?:sandbox|lab-bundle|lab-nav|lab-place|walker|engine)\b|\b(?:sandbox\/world|lab-(?:bundle|nav|place)\/)/;

/** The test files of a long run that needs no world, a file of 30 s or more on a runner: in the world tier too. */
const LONG = ["src/lab/bots/lang/link.test.ts"];

const HERE = dirname(new URL(import.meta.url).pathname);

/** The project's modules a module loads when it runs: its imports and re-exports but type-only ones, and its import()s. */
function loads(file: string): string[] {
    const source = ts.createSourceFile(file, readFileSync(file, "utf8"), ts.ScriptTarget.ES2022, false);
    const specifiers: string[] = [];
    const visit = (node: ts.Node): void => {
        if (ts.isImportDeclaration(node)) {
            if (
                node.importClause?.phaseModifier !== ts.SyntaxKind.TypeKeyword &&
                ts.isStringLiteral(node.moduleSpecifier)
            ) {
                specifiers.push(node.moduleSpecifier.text);
            }
        } else if (ts.isExportDeclaration(node)) {
            if (!node.isTypeOnly && node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
                specifiers.push(node.moduleSpecifier.text);
            }
        } else if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
            const arg = node.arguments.at(0);
            if (arg && ts.isStringLiteral(arg)) specifiers.push(arg.text);
        }
        ts.forEachChild(node, visit);
    };
    visit(source);
    return specifiers
        .filter((s) => s.startsWith(".") && /\.tsx?$/.test(s))
        .map((s) => resolve(dirname(file), s))
        .filter((f) => existsSync(f));
}

/** Whether a test file reads the world tier's files, itself or through a module it loads. */
function readsWorld(test: string): boolean {
    const seen = new Set<string>();
    const todo = [test];
    for (let file = todo.pop(); file !== undefined; file = todo.pop()) {
        if (seen.has(file)) continue;
        seen.add(file);
        if (WORLD_FILES.test(readFileSync(file, "utf8"))) return true;
        todo.push(...loads(file));
    }
    return false;
}

const tier = process.argv.at(2);
const mode = process.argv.at(3);
if ((tier !== "unit" && tier !== "world") || (mode !== undefined && mode !== "list")) {
    throw new Error("usage: node testTiers.ts unit|world [list]");
}
for (const f of LONG) if (!existsSync(resolve(HERE, f))) throw new Error(`testTiers.ts's LONG names ${f}, not there`);
const tests = globSync("src/**/*.test.ts", {cwd: HERE}).sort();
const files = tests.filter((f) => (LONG.includes(f) || readsWorld(resolve(HERE, f))) === (tier === "world"));
if (mode === "list") {
    console.log(files.join("\n"));
} else {
    // A test that spins never yields to node's own timeout: Gradle's task stops it (build.gradle.kts).
    const run = spawnSync(process.execPath, ["--test", "--test-timeout=300000", ...files], {
        cwd: HERE,
        stdio: "inherit",
    });
    process.exitCode = run.status ?? 1;
}
