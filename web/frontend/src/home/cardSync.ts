/**
 * The page's 3D cards, changed together: each card offers the frame it should show, and every card whose frame is new
 * has it loaded and decoded into its hidden slot, all of them at once; once every one is decoded, all fade in on the
 * same animation frame. While any is not (it fails, or is still decoding after {@link DECODE_GIVE_UP_MS}), every card
 * keeps the frame it shows, and they try again at the next offer. A card that fails {@link ALONE_AFTER} times in a row
 * holds the others up no longer: they change without it until its frames come again.
 *
 * Once they have changed, each card loads the frame it offered as the next, so that one is decoded before it is due.
 * Nothing is loaded while the tab is hidden.
 */

/** As long as a card's fade (home.css `.rv3-shot`). */
export const FADE_MS = 1200;
/** How long the cards wait for every frame's decode before keeping the frames they show. */
export const DECODE_GIVE_UP_MS = 4000;
/** The failed rounds in a row after which a card no longer holds the others up. */
export const ALONE_AFTER = 3;

/** One card: two slots, one shown, the other hidden. */
export interface CardView {
    /** The frame the card shows; null before its first. */
    shown(): string | null;
    /**
     * Puts `url` in the hidden slot once nothing there is seen any more, settled once it is decoded there or cannot be;
     * a frame already put there is only decoded again.
     */
    stage(url: string): Promise<void>;
    /** Fades the frame last staged in over the shown one. */
    flip(): void;
}

interface Card {
    /** The frame the card should show; null before its first offer. */
    wanted: string | null;
    /** The frame after it; null for none. */
    next: string | null;
    failures: number;
}

const cards = new Map<CardView, Card>();
let running = false;
let again = false;

/** Adds `view` to the page's cards; the returned function takes it away. */
export function joinCards(view: CardView): () => void {
    cards.set(view, {wanted: null, next: null, failures: 0});
    return () => {
        cards.delete(view);
    };
}

/** Says `view` should show `url`, and `next` after it; the cards change once every new frame is decoded. */
export function offerFrame(view: CardView, url: string, next: string | null): void {
    const card = cards.get(view);
    if (!card) return;
    card.wanted = url;
    card.next = next;
    schedule();
}

const sleep = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));
const nextPaint = () => new Promise<void>((done) => requestAnimationFrame(() => done()));

function schedule(): void {
    if (running) {
        again = true;
        return;
    }
    running = true;
    // Begun once the task that offered is done, so every card offered in it (one poll's frames) is in the round.
    void sleep(0)
        .then(round)
        .finally(() => {
            running = false;
            if (again) {
                again = false;
                schedule();
            }
        });
}

function due(): {view: CardView; card: Card; url: string}[] {
    const out: {view: CardView; card: Card; url: string}[] = [];
    for (const [view, card] of cards) {
        if (card.wanted != null && card.wanted !== view.shown()) out.push({view, card, url: card.wanted});
    }
    return out;
}

/** Each card's decode, or a failure after {@link DECODE_GIVE_UP_MS}. */
function staged(view: CardView, url: string): Promise<void> {
    return Promise.race([
        view.stage(url),
        sleep(DECODE_GIVE_UP_MS).then(() => Promise.reject(new Error("still decoding"))),
    ]);
}

async function round(): Promise<void> {
    if (document.visibilityState === "hidden") return;
    const batch = due();
    if (batch.length === 0) return;
    const results = await Promise.allSettled(batch.map((b) => staged(b.view, b.url)));
    const ready = batch.filter((_, i) => results[i].status === "fulfilled");
    for (const [i, b] of batch.entries()) b.card.failures = results[i].status === "fulfilled" ? 0 : b.card.failures + 1;
    if (batch.some((b, i) => results[i].status === "rejected" && b.card.failures < ALONE_AFTER)) return;
    if (ready.length === 0) return;
    await nextPaint();
    for (const b of ready) {
        if (cards.has(b.view)) b.view.flip();
    }
    await Promise.allSettled(
        ready.flatMap((b) => (b.card.next != null && cards.has(b.view) ? [staged(b.view, b.card.next)] : [])),
    );
}
