/// <reference types="vite/client" />

interface ImportMetaEnv {
    /** A stamp of the bake a static build ships with; unset in any other build. */
    readonly VITE_BAKE?: string;
}
