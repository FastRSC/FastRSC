import * as monaco from "monaco-editor";
import {cpu} from "./game/cpu.ts";
import type {LineCost, Note} from "./lang/code.ts";

// The tick's notes and costs on the code, drawn where they take no part in its wrapping: Monaco counts the text a
// decoration injects into a line when it wraps it, so a note or a cost there would wrap a line near the wrap column on
// one tick and not on the next, and move every line under it.

/** The class that shows a cost's value and unit: Monaco's line decorations take a class, not a text. */
const costClasses = new Map<string, string>();
let costSheet: CSSStyleSheet | null = null;

function costClass(units: number): string {
    const {value, unit} = cpu(units);
    const text = `${value} ${unit}`;
    let c = costClasses.get(text);
    if (c !== undefined) return c;
    if (!/^\d{1,3}(,\d{3}){0,2}$/.test(value) || value.length > 9)
        throw new Error(`a cost's value outside the gutter's column: ${value}`);
    if (!costSheet) {
        const style = document.createElement("style");
        document.head.append(style);
        costSheet = style.sheet;
        if (!costSheet) throw new Error("no style sheet for the costs");
    }
    c = `bl-cv${String(costClasses.size)}`;
    costSheet.insertRule(`.bl-code .cldr.${c}::before { content: "${value}"; }`);
    costSheet.insertRule(`.bl-code .cldr.${c}::after { content: " ${unit}"; }`);
    costClasses.set(text, c);
    return c;
}

/**
 * What each line took of the tick, as decorations in the gutter's column beside the line numbers (`.bl-cost`), on the
 * line's first row.
 */
export function costDecorations(costs: readonly LineCost[]): monaco.editor.IModelDeltaDecoration[] {
    return costs.map((c) => ({
        range: new monaco.Range(c.line + 1, 1, c.line + 1, 1),
        options: {linesDecorationsClassName: `bl-cost heat${String(c.heat)} ${costClass(c.units)}`},
    }));
}

/** The space between the notes and the edge of the code's view (code.css's --bl-note-room). */
const EDGE = 2;

/**
 * One line's notes, a content widget after its last character: one of the layer's, kept for the next line it takes. Its
 * notes go into its spans only while it is in the view, as Monaco places it: off it, they wait for it to come in.
 */
class LineNotes implements monaco.editor.IContentWidget {
    readonly allowEditorOverflow = false;
    private readonly id: string;
    private readonly outer = document.createElement("div");
    private readonly box = document.createElement("div");
    private readonly layer: NoteLayer;
    private position: monaco.editor.IContentWidgetPosition | null = null;
    line = 0;
    /** Its notes, as one key, and whether its spans have them yet. */
    private notes: readonly Note[] = [];
    private key = "";
    private stale = false;
    /** The width its box may take, to the view's edge. */
    private width = -1;
    /** Placed in the view at Monaco's last drawing. */
    private inView = false;
    /** The kind of the note its notes are cut in, or null when they are whole. */
    private cut: Note["cls"] | null = null;

    constructor(layer: NoteLayer, n: number) {
        this.layer = layer;
        this.id = `bl-notes-${String(n)}`;
        this.box.className = "bl-notes bl-tracenote";
        this.outer.className = "bl-notes-at";
        this.outer.append(this.box);
        this.box.addEventListener("mousedown", (e) => layer.pressed(this.line, e));
    }
    getId() {
        return this.id;
    }
    getDomNode() {
        return this.outer;
    }
    getPosition() {
        return this.position;
    }
    /** Its size as Monaco places it: none, so that Monaco never moves it left over the code to fit it in the view. */
    beforeRender(): monaco.editor.IDimension {
        return {width: 0, height: 0};
    }
    afterRender(_at: unknown, coordinate: monaco.editor.IContentWidgetRenderedCoordinate | null) {
        const was = this.inView;
        this.inView = coordinate !== null;
        if (!coordinate) return;
        const width = Math.max(0, Math.floor(this.layer.right() - coordinate.left - EDGE));
        const resized = width !== this.width;
        if (resized) {
            this.width = width;
            this.box.style.maxWidth = `${String(width)}px`;
        }
        if (this.stale) this.write();
        else if (resized || !was) this.fit();
    }

    /** At `line`'s end, or nowhere. */
    place(editor: monaco.editor.ICodeEditor, line: number | null, column = 1) {
        this.line = line ?? 0;
        this.position =
            line === null
                ? null
                : {
                      position: {lineNumber: line, column},
                      preference: [monaco.editor.ContentWidgetPositionPreference.EXACT],
                  };
        if (line === null) {
            this.notes = [];
            this.key = "";
            this.stale = false;
            this.inView = false;
            this.mark(null);
        }
        editor.layoutContentWidget(this);
    }

    /** Its line's notes, in their order. */
    show(notes: readonly Note[], key: string) {
        if (key === this.key) return;
        this.notes = notes;
        this.key = key;
        if (this.inView) this.write();
        else this.stale = true;
    }

    /** Its notes into its spans, each its own, the spans there kept. */
    private write() {
        this.stale = false;
        const spans = this.box.children;
        while (spans.length > this.notes.length) spans[spans.length - 1].remove();
        this.notes.forEach((n, i) => {
            const span = spans[i] ?? this.box.appendChild(document.createElement("span"));
            const cls = `bl-tracenote ${n.cls}`;
            const text = `\u00a0\u00a0${n.text}`;
            if (span.className !== cls) span.className = cls;
            if (span.textContent !== text) span.textContent = text;
        });
        this.fit();
    }

    /** Whether its notes fit its width, from their texts' widths: no layout is read. */
    fit() {
        if (!this.inView) return;
        let right = 0;
        for (const n of this.notes) {
            right += this.layer.textWidth(`\u00a0\u00a0${n.text}`, this.box);
            if (right > this.width) {
                this.mark(n.cls);
                return;
            }
        }
        this.mark(null);
    }

    /** Its notes cut in a note of kind `cut`, or whole: a cut box takes the pointer for its hover, and its "…" the cut note's colour. */
    private mark(cut: Note["cls"] | null) {
        const tip = cut === null ? null : this.notes.map((n) => n.text).join("  ");
        if (cut === this.cut && tip === (this.box.dataset.tip ?? null)) return;
        this.cut = cut;
        this.box.className = cut === null ? "bl-notes bl-tracenote" : `bl-notes bl-tracenote cut ${cut}`;
        if (tip === null) delete this.box.dataset.tip;
        else this.box.dataset.tip = tip;
    }
}

/** How many texts' widths are kept: the notes' texts repeat from tick to tick. */
const WIDTHS_KEPT = 4096;

/**
 * The notes at the lines' ends, each line's in a content widget of its own after the line's last character, on its last
 * row when it wraps: they are not in the line's text, so they take no part in its wrapping and the caret never goes into
 * one. A line's notes too long for the view are cut with "…", and say themselves whole on a hover. Monaco places them as
 * it draws the code, so they follow its scrolling and folding in the same frame; an edit or another file takes them off
 * at once, until the trace is of the text shown again.
 */
export class NoteLayer {
    private readonly editor: monaco.editor.ICodeEditor;
    /** Every widget made, each added to the editor once: those of no line are placed nowhere. */
    private readonly all: LineNotes[] = [];
    private readonly byLine = new Map<number, LineNotes>();
    private readonly free: LineNotes[] = [];
    private readonly subs: monaco.IDisposable[];
    /** The width of the code's view, its scrollbar's aside. */
    private viewWidth = 0;
    /** The notes' texts' widths, in the notes' font, measured on a canvas. */
    private readonly widths = new Map<string, number>();
    private context: CanvasRenderingContext2D | null = null;
    private readonly fontsLoaded = () => {
        this.widths.clear();
        for (const w of this.byLine.values()) w.fit();
    };

    constructor(editor: monaco.editor.ICodeEditor) {
        this.editor = editor;
        const layout = () => {
            const l = editor.getLayoutInfo();
            this.viewWidth = l.contentWidth - l.verticalScrollbarWidth;
        };
        layout();
        this.subs = [
            editor.onDidLayoutChange(layout),
            editor.onDidChangeModel(() => this.clear()),
            editor.onDidChangeModelContent(() => this.clear()),
        ];
        document.fonts.addEventListener("loadingdone", this.fontsLoaded);
    }

    /** The right edge of the code's view, in the coordinates Monaco places the widgets in. */
    right(): number {
        return this.editor.getScrollLeft() + this.viewWidth;
    }

    /** The width of `text` in the font of `box`. */
    textWidth(text: string, box: HTMLElement): number {
        let w = this.widths.get(text);
        if (w !== undefined) return w;
        if (!this.context) {
            this.context = document.createElement("canvas").getContext("2d");
            if (!this.context) throw new Error("no canvas to measure the notes on");
            const s = getComputedStyle(box);
            this.context.font = `${s.fontStyle} ${s.fontWeight} ${s.fontSize} ${s.fontFamily}`;
        }
        w = this.context.measureText(text).width;
        if (this.widths.size >= WIDTHS_KEPT) this.widths.clear();
        this.widths.set(text, w);
        return w;
    }

    /** Shows `notes` on the model's lines (from 0), each line's in the order given; the lines with none, none. */
    set(model: monaco.editor.ITextModel, notes: readonly Note[]) {
        const lines = new Map<number, Note[]>();
        for (const n of notes) {
            const on = lines.get(n.line + 1);
            if (on) on.push(n);
            else lines.set(n.line + 1, [n]);
        }
        for (const [line, w] of this.byLine) {
            if (lines.has(line)) continue;
            this.byLine.delete(line);
            w.place(this.editor, null);
            this.free.push(w);
        }
        for (const [line, on] of lines) {
            let w = this.byLine.get(line);
            if (!w) {
                w = this.free.pop() ?? this.make();
                this.byLine.set(line, w);
                w.place(this.editor, line, model.getLineMaxColumn(line));
            }
            w.show(
                on,
                on.length === 1
                    ? `${on[0].cls}\u0000${on[0].text}`
                    : on.map((n) => `${n.cls}\u0000${n.text}`).join("\u0001"),
            );
        }
    }

    clear() {
        for (const w of this.byLine.values()) {
            w.place(this.editor, null);
            this.free.push(w);
        }
        this.byLine.clear();
    }

    dispose() {
        document.fonts.removeEventListener("loadingdone", this.fontsLoaded);
        for (const s of this.subs) s.dispose();
        for (const w of this.all) this.editor.removeContentWidget(w);
    }

    private make(): LineNotes {
        const w = new LineNotes(this, this.all.length);
        this.all.push(w);
        this.editor.addContentWidget(w);
        return w;
    }

    /** A press on a cut box: the caret to its line's end, as a press past the code's end puts it. */
    pressed(line: number, e: MouseEvent) {
        const model = this.editor.getModel();
        if (e.button !== 0 || !model) return;
        e.preventDefault();
        e.stopPropagation();
        const end = new monaco.Position(line, model.getLineMaxColumn(line));
        const from = this.editor.getSelection();
        this.editor.setSelection(
            e.shiftKey && from
                ? monaco.Selection.fromPositions(from.getSelectionStart(), end)
                : monaco.Selection.fromPositions(end),
        );
        this.editor.focus();
    }
}
