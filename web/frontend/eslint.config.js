import {shared, tooltipsOnly} from "@rsc-map-renderer/eslint-config";

// The viewer's lint rules, as every package that compiles its sources lints with them.

// The libraries declare no side effects, so a value from either index bundles the whole library (three.js and the
// 3D view with it): the home page's pages, which draw no 3D view of their own, import by file.
const LIBRARY_INDEXES = ["@rsc-map-renderer/world3d", "@rsc-map-renderer/livemap"].map((name) => ({
    name,
    message: "Import the file (`@rsc-map-renderer/world3d/ui/Tooltip.tsx`): the index bundles the whole library.",
    allowTypeImports: true,
}));

// Bot scripts are checked by their own tsconfig, as the lab's editor checks them.
export default [
    {ignores: ["src/lab/bots/scripts/"]},
    ...shared,
    ...tooltipsOnly,
    {
        files: ["src/home/**", "src/staff/**", "src/character/**", "src/*.ts", "src/*.tsx"],
        rules: {"@typescript-eslint/no-restricted-imports": ["error", {paths: LIBRARY_INDEXES}]},
    },
];
