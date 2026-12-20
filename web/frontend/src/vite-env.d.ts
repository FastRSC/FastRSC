/// <reference types="vite/client" />

// Monaco's TypeScript colouring, which it ships without its types.
declare module "monaco-editor/languages/definitions/typescript/typescript.js" {
    import type {languages} from "monaco-editor";
    export const conf: languages.LanguageConfiguration;
    export const language: languages.IMonarchLanguage;
}
