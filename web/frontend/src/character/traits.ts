import type {ClientFlags} from "../world/stock/model";

/** What of a character the realm's conf has: none of its fatigue without fatigue, nor quest points with OpenPK's. */
export type Traits = Pick<ClientFlags, "fatigue" | "openpkPoints">;

/** Every fact, where the realm's conf is not known. */
export const ALL_TRAITS: Traits = {fatigue: true, openpkPoints: false};
