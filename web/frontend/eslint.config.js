import {shared, tooltipsOnly} from "@rsc-map-renderer/eslint-config";

// The viewer's lint rules, as every package that compiles its sources lints with them.

// Bot scripts are checked by their own tsconfig, as the lab's editor checks them.
export default [{ignores: ["src/lab/bots/scripts/"]}, ...shared, ...tooltipsOnly];
