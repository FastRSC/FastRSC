// Items as the client draws and names them, for every panel and screen.
import type {StockAssets} from "./assets.ts";
import type {GuiModel, ItemInfo} from "./model.ts";
import type {Surface} from "./surface.ts";

/** An item's name as the client shows it: a certificate's with " Certificate" (ItemDef.asNote). */
export function itemName(info: ItemInfo | null, noted: boolean, certAsNotes: boolean): string {
    const name = info?.name ?? "";
    return noted && !certAsNotes ? `${name} Certificate` : name;
}

/**
 * An item's picture in a `width` by `height` slot as the inventory draws it (mudclient.java:8164-8197): a note's item
 * over the note, a certificate as the certificate.
 */
export function drawItemPicture(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    id: number,
    noted: boolean,
    x: number,
    y: number,
    width = 48,
    height = 32,
): void {
    const art = a.item(id);
    if (noted) {
        if (model.flags.certAsNotes) {
            s.drawSpriteClipping(a.note.sprite, x, y, width, height, a.note.mask, a.note.blueMask);
            if (art !== null) {
                const w = Math.trunc((width * 33) / 48);
                const h = Math.trunc((height * 23) / 32);
                s.drawSpriteClipping(art.sprite, x + 7, y + 4, w, h, art.mask, art.blueMask);
            }
        } else {
            s.drawSpriteClipping(a.certificate.sprite, x, y, width, height, a.certificate.mask, a.certificate.blueMask);
        }
    } else if (art !== null) {
        s.drawSpriteClipping(art.sprite, x, y, width, height, art.mask, art.blueMask);
    }
}

/** An item in a 48 by 32 slot with a stack's amount in `amountColour` at the top left (:8164-8197). */
export function drawItem(
    s: Surface,
    a: StockAssets,
    model: GuiModel,
    id: number,
    noted: boolean,
    x: number,
    y: number,
    amount: number,
    amountColour: number,
): void {
    drawItemPicture(s, a, model, id, noted, x, y);
    if (noted || model.item(id)?.stackable === true) s.drawString(String(amount), 1 + x, y + 10, amountColour, 1);
}
