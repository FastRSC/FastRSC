/** A stack's count as the game's client draws it in a slot, and its colour: the slot's own, or the K's or the M's. */
export interface StackCountLabel {
    text: string;
    tone: "" | "k" | "m";
}

/**
 * The client's label for a stack of `n`: whole below 100,000, then whole thousands ("100K", in white), then from
 * 10,000,000 whole millions ("10M", in green); each rounded down.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L816-L824
 */
export function stackCountLabel(n: number): StackCountLabel {
    if (n < 100_000) return {text: String(n), tone: ""};
    if (n < 10_000_000) return {text: `${Math.trunc(n / 1000)}K`, tone: "k"};
    return {text: `${Math.trunc(n / 1_000_000)}M`, tone: "m"};
}

/**
 * Whether the client draws a carried or worn stack's count: for any stackable item or bank note, even one of it, and
 * never for one of anything else. A stack of more than one is stackable even before its item's definition is known.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L8064-L8067
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L8203-L8206
 */
export function showsStackCount(amount: number, stackable: boolean | undefined, noted: boolean): boolean {
    return amount > 1 || stackable === true || noted;
}
