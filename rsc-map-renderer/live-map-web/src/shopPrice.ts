/**
 * What `amount` of an item costs from a shop holding `stock` of the `base` it holds at rest, one unit at a time, the
 * stock moving by one with each: `modifier` is the shop's buy or sell price modifier, in percent of the item's
 * `basePrice`, as `buying` says. Integers wrap as Java's do.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/util/GenUtil.java#L153">GenUtil.computeItemCost</a>
 */
export function shopPrice(
    basePrice: number,
    base: number,
    modifier: number,
    buying: boolean,
    amount: number,
    stock: number,
    sensitivity: number,
): number {
    let cost = 0;
    for (let k = 0; k < amount; k++) {
        let offset = Math.imul(sensitivity, base + (buying ? k : -k) - stock);
        if (offset < -100) offset = -100;
        else if (offset > 100) offset = 100;
        let scaling = modifier + offset;
        if (scaling < 10) scaling = 10;
        cost = (cost + Math.trunc(Math.imul(basePrice, scaling) / 100)) | 0;
    }
    return cost;
}
