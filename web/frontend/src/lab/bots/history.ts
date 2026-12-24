/** A place in one of the editor's files. */
export interface Place {
    file: string;
    line: number;
    column: number;
    /** The editor's scroll there, which going back or forward to it restores. */
    top?: number;
}

/** A cursor move of this many lines or more within a file is a jump, as in VS Code. */
export const JUMP_LINES = 10;

/**
 * The editor's back and forward: the places jumped from. A jump is to another file, or {@link JUMP_LINES} lines or more
 * within one; going back or forward is no jump.
 */
export class History {
    private back: Place[] = [];
    private forward: Place[] = [];
    private here: Place | null = null;

    get canBack(): boolean {
        return this.back.length > 0;
    }

    get canForward(): boolean {
        return this.forward.length > 0;
    }

    /** The cursor is at `to`: the place it left is kept if this was a jump. */
    moved(to: Place): void {
        const from = this.here;
        this.here = to;
        if (from && (from.file !== to.file || Math.abs(from.line - to.line) >= JUMP_LINES)) {
            this.back.push(from);
            this.forward = [];
        }
    }

    /** The cursor is at `to` because the text changed under it (typed, pasted, undone): never a jump. */
    settle(to: Place): void {
        this.here = to;
    }

    /** The place to go back to, now `here`; null when there is none. */
    goBack(): Place | null {
        return this.step(this.back, this.forward);
    }

    /** The place to go forward to, now `here`; null when there is none. */
    goForward(): Place | null {
        return this.step(this.forward, this.back);
    }

    /** Forgets every place: the script was replaced. */
    clear(): void {
        this.back = [];
        this.forward = [];
        this.here = null;
    }

    private step(from: Place[], to: Place[]): Place | null {
        const p = from.pop();
        if (!p) return null;
        if (this.here) to.push(this.here);
        this.here = p;
        return p;
    }
}
