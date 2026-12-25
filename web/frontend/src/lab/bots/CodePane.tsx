import * as monaco from "monaco-editor";
import {useCallback, useEffect, useEffectEvent, useRef, useState} from "react";
import {marksOn} from "./lang/code.ts";
import {formatScript} from "./lang/format.ts";
import {LIBRARY_MODULE} from "./lang/names.ts";
import {REALMS, type Realm} from "./lang/api.ts";
import {packageFile, shownText} from "./lang/declarations.ts";
import {exportsOf, importEdit, importedFrom, type Export} from "./lang/imports.ts";
import type {Compiled} from "./lang/ir.ts";
import type {FileError, Files} from "./lang/modules.ts";
import type {TickResult} from "./lang/value.ts";
import {API_FILES, LIBRARY_ITEMS, LIBRARY_SOURCE} from "./scriptSources.ts";
import {isExample} from "./examples.ts";
import {DataTips, Tooltip} from "@rsc-map-renderer/world3d";
import {PageIcon} from "../../home/icons";
import "./code.css";
import {History, type Place} from "./history.ts";
import {costDecorations, NoteLayer} from "./traceMarks.ts";
import EditorWorker from "monaco-editor/editor/editor.worker.js?worker";
import TsWorker from "monaco-editor/language/typescript/ts.worker.js?worker";

// Monaco's workers, bundled: left to itself, a built page's editor worker imports a path the bundle does not have. The
// scripts are TypeScript, the one language with a worker of its own here.
self.MonacoEnvironment = {
    getWorker: (_, label) => (label === "typescript" || label === "javascript" ? new TsWorker() : new EditorWorker()),
};

const LIBRARY_FILE = `node_modules/${LIBRARY_MODULE}/index.ts`;

/**
 * The files the lab gives a script, read-only, by their tabs' names: the library, the package a script imports, at its
 * installed path; and the files of the API's two packages, @fastrsc/radium and what @fastrsc/kimchi adds to it, each at
 * its installed path (`@fastrsc/radium/bot.d.ts`), all checked with whichever realm is picked, each as that realm's
 * editor shows it.
 */
export const LIBRARY_TAB = LIBRARY_MODULE;
/** The API's files, by their tabs' names, and their texts by the realm picked. */
const API_TEXTS = new Map(
    API_FILES.map((f) => [packageFile(f.path), new Map(REALMS.map((r) => [r, shownText(f.text, r)]))] as const),
);
export const BUILT_INS: readonly string[] = [LIBRARY_TAB, ...API_TEXTS.keys()];

const WORKFLOWS = LIBRARY_ITEMS.map((f) => f.name);

/** What a script may import: the library's functions. */
const EXPORTS = exportsOf(WORKFLOWS);

/** The edit importing `e` into the script `model`, as Monaco takes it. */
function importInto(model: monaco.editor.ITextModel, e: Export): monaco.languages.TextEdit | null {
    const edit = importEdit(model.getValue(), e);
    if (!edit) return null;
    const from = model.getPositionAt(edit.at);
    const to = model.getPositionAt(edit.end);
    return {range: new monaco.Range(from.lineNumber, from.column, to.lineNumber, to.column), text: edit.text};
}

/**
 * Imports as an editor adds them: completions of the names not imported yet, which add the import, and a quick fix
 * on an unknown name. Monaco's TypeScript offers neither for modules.
 */
/** Where TypeScript's worker found something. */
interface Located {
    fileName: string;
    textSpan: {start: number; length: number};
}

/**
 * TypeScript's references, without the declaration when the editor asks for that: with one use left, Go to References
 * and a ctrl-click on a declaration go straight to it, as in VS Code.
 */
function references() {
    monaco.languages.registerReferenceProvider("typescript", {
        async provideReferences(model, position, context) {
            const worker = await (await monaco.typescript.getTypeScriptWorker())(model.uri);
            const file = model.uri.toString();
            const at = model.getOffsetAt(position);
            const [refs, defs] = (await Promise.all([
                worker.getReferencesAtPosition(file, at),
                context.includeDeclaration ? [] : worker.getDefinitionAtPosition(file, at),
            ])) as [Located[] | undefined, Located[] | undefined];
            const declared = new Set((defs ?? []).map((d) => `${d.fileName}:${d.textSpan.start}`));
            return (refs ?? []).flatMap((r) => {
                const m = monaco.editor.getModel(monaco.Uri.parse(r.fileName));
                if (!m || declared.has(`${r.fileName}:${r.textSpan.start}`)) return [];
                const from = m.getPositionAt(r.textSpan.start);
                const to = m.getPositionAt(r.textSpan.start + r.textSpan.length);
                return [{uri: m.uri, range: monaco.Range.fromPositions(from, to)}];
            });
        },
    });
}

/** The person's files' models, by path: what the editor edits, imports into and formats. */
const userModels = new Map<string, monaco.editor.ITextModel>();
const isScript = (model: monaco.editor.ITextModel) => userModels.get(model.uri.path.slice(1)) === model;

function importHelp() {
    // Nothing to free: the actions are plain data.
    const dispose = () => undefined;
    monaco.languages.registerCompletionItemProvider("typescript", {
        triggerCharacters: [],
        provideCompletionItems(model, position) {
            if (!isScript(model)) return {suggestions: []};
            const word = model.getWordUntilPosition(position);
            const before = model.getLineContent(position.lineNumber).slice(0, word.startColumn - 1);
            if (/[.\w]\s*$/.test(before) || /^\s*import\b/.test(before)) return {suggestions: []};
            const text = model.getValue();
            const range = new monaco.Range(position.lineNumber, word.startColumn, position.lineNumber, word.endColumn);
            const suggestions: monaco.languages.CompletionItem[] = [];
            for (const e of EXPORTS) {
                if (importedFrom(text, e.from).includes(e.name)) continue;
                const add = importInto(model, e);
                suggestions.push({
                    label: {label: e.name, description: e.from},
                    kind: e.type
                        ? monaco.languages.CompletionItemKind.Interface
                        : e.name === "bot" || /^[A-Z]/.test(e.name)
                          ? monaco.languages.CompletionItemKind.Variable
                          : monaco.languages.CompletionItemKind.Function,
                    detail: `Add import from "${e.from}"`,
                    insertText: e.name,
                    range,
                    additionalTextEdits: add ? [add] : [],
                });
            }
            return {suggestions};
        },
    });
    monaco.languages.registerCodeActionProvider("typescript", {
        provideCodeActions(model, _range, context) {
            if (!isScript(model)) return {actions: [], dispose};
            const actions: monaco.languages.CodeAction[] = [];
            for (const m of context.markers) {
                const name = /Cannot find name '(\w+)'|^`(\w+)` is in @fastrsc/.exec(m.message);
                const e = EXPORTS.find((x) => x.name === (name?.[1] ?? name?.[2]));
                const add = e && importInto(model, e);
                if (!e || !add || actions.some((a) => a.title.endsWith(` ${e.name}`))) continue;
                actions.push({
                    title: `Import from "${e.from}": ${e.name}`,
                    kind: "quickfix",
                    diagnostics: [m],
                    isPreferred: true,
                    edit: {edits: [{resource: model.uri, textEdit: add, versionId: model.getVersionId()}]},
                });
            }
            return {actions, dispose};
        },
    });
}
const uri = (name: string) => monaco.Uri.parse(`file:///${name}`);

/** Where an API file's tab's file is installed. */
const installed = (tab: string) => `node_modules/${tab}`;

/**
 * The lab's files' models, the API's files as `realm`'s editor shows them: a file's text set when the realm changes
 * it, and the scripts checked again against them. The model is kept, its version moving on: TypeScript's worker
 * takes a file of the version it has already read as the text it read, so a model made again at its path, at version 1
 * again, would leave the scripts checked against the other realm's text.
 */
function loadBuiltIns(realm: Realm) {
    if (!monaco.editor.getModel(uri(LIBRARY_FILE)))
        monaco.editor.createModel(LIBRARY_SOURCE, "typescript", uri(LIBRARY_FILE));
    let changed = false;
    for (const [tab, texts] of API_TEXTS) {
        const text = texts.get(realm) ?? "";
        const model = monaco.editor.getModel(uri(installed(tab)));
        if (!model) monaco.editor.createModel(text, "typescript", uri(installed(tab)));
        else if (model.getValue() !== text) {
            model.setValue(text);
            changed = true;
        }
    }
    if (changed) checkAgain();
}

/** A tab's model: a person's file's, or one of the lab's. */
function modelOf(tab: string): monaco.editor.ITextModel | null {
    if (tab === LIBRARY_TAB) return monaco.editor.getModel(uri(LIBRARY_FILE));
    if (API_TEXTS.has(tab)) return monaco.editor.getModel(uri(installed(tab)));
    return userModels.get(tab) ?? null;
}

/** A model's tab. */
function tabOf(model: monaco.editor.ITextModel): string {
    const path = model.uri.path.slice(1);
    if (path === LIBRARY_FILE) return LIBRARY_TAB;
    const tab = path.replace(/^node_modules\//, "");
    return API_TEXTS.has(tab) ? tab : path;
}

/**
 * Has TypeScript check every model again. Monaco checks a model when its own text changes, not when a file it reads
 * does (microsoft/monaco-editor#3202), but checks them all when the extra libraries are set: here, set as they are.
 */
function checkAgain() {
    const ts = monaco.typescript.typescriptDefaults;
    ts.setExtraLibs(Object.entries(ts.getExtraLibs()).map(([filePath, lib]) => ({filePath, content: lib.content})));
}

/** Monaco's TypeScript, set up as the scripts folder's tsconfig sets up tsc; the API files as models of their own. */
function setUp() {
    const ts = monaco.typescript;
    ts.typescriptDefaults.setCompilerOptions({
        target: ts.ScriptTarget.ESNext,
        module: ts.ModuleKind.ESNext,
        moduleResolution: ts.ModuleResolutionKind.NodeJs,
        noLib: true,
        strict: true,
        allowNonTsExtensions: true,
        // A person's files import each other as "./x" or "./x.ts", as the bot compiler takes both.
        allowImportingTsExtensions: true,
        noEmit: true,
        // A model's file name is its URI, which Monaco writes with the package's "@" as "%40": the packages resolve to
        // those names, or the open library tab would be a second copy of the library that no script imports.
        baseUrl: "file:///",
        paths: {"@fastrsc/*": ["node_modules/%40fastrsc/*"]},
    });
    ts.typescriptDefaults.setEagerModelSync(true);
    // Imports are fixed, code formatted and references found by the lab's own providers: TypeScript's quick fixes offer
    // the same imports again, laid out wrongly, its formatter is not Prettier, and its references always include the
    // declaration.
    ts.typescriptDefaults.setModeConfiguration({
        ...ts.typescriptDefaults.modeConfiguration,
        codeActions: false,
        references: false,
        documentRangeFormattingEdits: false,
        onTypeFormattingEdits: false,
    });
    importHelp();
    references();
    monaco.languages.registerDocumentFormattingEditProvider("typescript", {
        async provideDocumentFormattingEdits(model) {
            if (!isScript(model)) return [];
            const text = model.getValue();
            // A script Prettier cannot parse stays as it is: its errors are marked already.
            const formatted = await formatScript(text, EXPORTS).catch(() => text);
            return formatted === text ? [] : [{range: model.getFullModelRange(), text: formatted}];
        },
    });
    monaco.editor.defineTheme("fastrsc", {
        base: "vs-dark",
        inherit: true,
        rules: [
            {token: "keyword", foreground: "c792ea"},
            {token: "string", foreground: "c3e88d"},
            {token: "number", foreground: "f78c6c"},
            {token: "comment", foreground: "7f8896", fontStyle: "italic"},
            {token: "type", foreground: "ffcb6b"},
        ],
        colors: {
            "editor.background": "#12161c",
            "editorGutter.background": "#12161c",
            "editor.lineHighlightBackground": "#ffffff09",
            "editorLineNumber.foreground": "#5b6470",
        },
    });
}

/** TypeScript's errors in the person's files, and the texts and the realm they are of. */
export interface TypeCheck {
    files: Files;
    realm: Realm;
    errors: readonly FileError[];
}

/** A message as TypeScript chains it, on one line. */
type Message = string | {messageText: string; next?: Message[]};
const flat = (m: Message): string =>
    typeof m === "string" ? m : [m.messageText, ...(m.next ?? []).map(flat)].join(" ");

/** How long the files rest before TypeScript checks them again. */
const CHECK_MS = 100;

/**
 * TypeScript's errors in the person's files as its worker has them now, or null when a file changed while it checked:
 * the errors are of texts no longer there. Warnings and suggestions, deprecations among them, are not errors.
 */
async function typeErrors(): Promise<Omit<TypeCheck, "realm"> | null> {
    const models = [...userModels];
    const versions = models.map(([, m]) => m.getVersionId());
    const files: Files = new Map(models.map(([p, m]) => [p, m.getValue()]));
    // Each file's text as it is now, sent to the worker before it is asked.
    const worker = await (await monaco.typescript.getTypeScriptWorker())(...models.map(([, m]) => m.uri));
    const ignored = monaco.typescript.typescriptDefaults.getDiagnosticsOptions().diagnosticCodesToIgnore ?? [];
    const errors: FileError[] = [];
    for (const [path, m] of models) {
        if (m.isDisposed()) return null;
        const name = m.uri.toString();
        const found = await Promise.all([worker.getSyntacticDiagnostics(name), worker.getSemanticDiagnostics(name)]);
        for (const d of found.flat()) {
            if (d.category !== 1 || ignored.includes(d.code)) continue;
            const at = d.start ?? 0;
            errors.push({file: path, at, end: at + (d.length ?? 0), message: flat(d.messageText)});
        }
    }
    const same = models.every(([, m], i) => !m.isDisposed() && m.getVersionId() === versions[i]);
    return same && models.length === userModels.size ? {files, errors} : null;
}

let ready = false;

/** A file's text replaced as an edit, so Ctrl+Z brings back what it was. */
function replaceText(model: monaco.editor.ITextModel, text: string) {
    model.pushStackElement();
    model.pushEditOperations([], [{range: model.getFullModelRange(), text}], () => null);
    model.pushStackElement();
}

/** A file changed elsewhere while the page had unsaved edits of it: the folder's text, or null when it deleted it. */
export interface Conflict {
    elsewhere: string;
    theirs: string | null;
}

/**
 * A person's files in Monaco, each a model of its own, checked by TypeScript against the bot API, the library and each
 * other: completions, hovers, ctrl-click to a definition (the library's and the API's open read-only), and the bot
 * compiler's errors too; the files open as tabs, each with its own place in it; with the latest tick on the files that
 * ran it: each `if`'s condition tinted held or not, the steps passed ✓, the warnings ⚠, and the step the tick ended in.
 */
export function CodePane(props: {
    files: Files;
    /** The files open, in their order, by path or by the lab's names (BUILT_INS); and the one shown. */
    tabs: readonly string[];
    active: string | null;
    /** A file asked to be shown: a tab clicked, or another file gone to (a ctrl-click), opened when it is not. */
    onOpen: (tab: string) => void;
    onClose: (tab: string) => void;
    /** A tab dragged to `to`, the place among the tabs it is to have. */
    onMove: (tab: string, to: number) => void;
    onText: (path: string, text: string) => void;
    /** The scripts, the one the run is of, and the editor's "Run this file" on another. */
    scripts: ReadonlySet<string>;
    running: string | null;
    onRunScript: (path: string) => void;
    /** Whether the files' tree shows, and its toggle. */
    tree: boolean;
    onTree: () => void;
    errors: readonly FileError[];
    /** The latest tick, and the program that ran it: its files are marked where they are as it had them. */
    run: TickResult | null;
    program: Compiled | null;
    /** The realm the script runs in: its API is the one checked with. */
    realm: Realm;
    /** The shown file's conflict, and its settling. */
    conflict: Conflict | null;
    onResolve: (take: "mine" | "theirs") => void;
    /** TypeScript's errors, each time it has checked the files as they are. */
    onTypes: (check: TypeCheck) => void;
    /** Out of sight, the editor and its checking kept. */
    hidden?: boolean;
    /** A line to go to, from 1, in the file of `tab`, opening it, and selected: each new `n` goes again. */
    goTo?: {tab: string; line: number; n: number} | null;
}) {
    const {files, tabs, active, errors, run, program, realm, conflict} = props;
    const hostRef = useRef<HTMLDivElement>(null);
    const stripRef = useRef<HTMLDivElement>(null);
    const diffHostRef = useRef<HTMLDivElement>(null);
    const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
    const traceRef = useRef<monaco.editor.IEditorDecorationsCollection | null>(null);
    const notesRef = useRef<NoteLayer | null>(null);
    /** The editor's element, for the hovers of the notes cut short. */
    const [tipRoot, setTipRoot] = useState<HTMLDivElement | null>(null);
    const hostAt = useCallback((el: HTMLDivElement | null) => {
        hostRef.current = el;
        setTipRoot(el);
    }, []);
    const scriptKeyRef = useRef<monaco.editor.IContextKey<boolean> | null>(null);
    const onTextRef = useRef(props.onText);
    const onOpenRef = useRef(props.onOpen);
    const onTypesRef = useRef(props.onTypes);
    const onRunScriptRef = useRef(props.onRunScript);
    const closeRef = useRef(props.onClose);
    const checksRef = useRef(0);
    // While the page puts text into a model, its change is not the person's edit.
    const applyingRef = useRef(false);
    const subsRef = useRef(new Map<string, monaco.IDisposable>());
    /** Each tab's place in its file: the cursor, the selection, the scroll. */
    const viewsRef = useRef(new Map<string, monaco.editor.ICodeEditorViewState | null>());
    /** The tab the editor shows, and where to put it in the file once it shows: a ctrl-click's target. */
    const shownRef = useRef<string | null>(null);
    const whereRef = useRef<{tab: string; where: monaco.IRange | monaco.IPosition; top?: number} | null>(null);
    const [shown, setShown] = useState<string | null>(null);
    /** The folder's text being compared, while it is the conflict's. */
    const [comparing, setComparing] = useState<string | null>(null);
    const [dragged, setDragged] = useState<string | null>(null);
    const historyRef = useRef(new History());
    const [nav, setNav] = useState({back: false, forward: false});
    /** Shows a tab's file, or none; set up with the editor. */
    const showRef = useRef<((tab: string | null) => void) | null>(null);
    /** Goes to `where` in the file of `tab`, opening it; set up with the editor. */
    const goRef = useRef<((tab: string, where?: monaco.IRange | monaco.IPosition) => void) | null>(null);
    /** Goes back or forward; set up with the editor. */
    const stepRef = useRef<((back: boolean) => void) | null>(null);

    useEffect(() => {
        onTextRef.current = props.onText;
        onOpenRef.current = props.onOpen;
        onTypesRef.current = props.onTypes;
        onRunScriptRef.current = props.onRunScript;
        closeRef.current = props.onClose;
    }, [props.onText, props.onOpen, props.onTypes, props.onRunScript, props.onClose]);

    useEffect(() => {
        const host = hostRef.current;
        if (!host) return;
        if (!ready) {
            setUp();
            ready = true;
        }
        const costs = parseFloat(getComputedStyle(host).getPropertyValue("--bl-cost-col"));
        if (!(costs > 0)) throw new Error("the costs' column has no width: --bl-cost-col");
        const editor = monaco.editor.create(host, {
            model: null,
            theme: "fastrsc",
            ariaLabel: "Code",
            automaticLayout: true,
            fixedOverflowWidgets: true,
            fontFamily: getComputedStyle(host).getPropertyValue("--ov-mono") || "monospace",
            fontSize: 13,
            lineHeight: 20,
            tabSize: 4,
            insertSpaces: true,
            minimap: {enabled: false},
            // Room for three digits; a longer file widens the gutter itself.
            lineNumbersMinChars: 3,
            // The column of what each line took of the tick, there with no run as with one: the code's room stays.
            lineDecorationsWidth: costs,
            // The scripts' Prettier width, which the page always has room for.
            wordWrap: "bounded",
            wordWrapColumn: 80,
            scrollBeyondLastLine: false,
            padding: {top: 8, bottom: 8},
            renderLineHighlight: "all",
            stickyScroll: {enabled: false},
        });
        const history = historyRef.current;
        const views = viewsRef.current;
        const place = (): Place => {
            const p = editor.getPosition() ?? {lineNumber: 1, column: 1};
            return {file: shownRef.current ?? "", line: p.lineNumber, column: p.column, top: editor.getScrollTop()};
        };
        const showNav = () => setNav({back: history.canBack, forward: history.canForward});
        // While the editor is moved here, its cursor moves are not the user's.
        let moving = false;
        const at = (where: monaco.IRange | monaco.IPosition) => {
            if ("startLineNumber" in where) {
                editor.setSelection(where);
                editor.revealRangeInCenter(where);
            } else {
                editor.setPosition(where);
                editor.revealPositionInCenterIfOutsideViewport(where);
            }
        };
        showRef.current = (tab) => {
            const model = tab === null ? null : modelOf(tab);
            moving = true;
            const w = whereRef.current;
            // Going to a place in the file: where it opens is no stop on the way, and back never lands there.
            const going = model !== null && w?.tab === tab;
            if (editor.getModel() !== model) {
                const from = shownRef.current;
                if (from !== null && editor.getModel()) views.set(from, editor.saveViewState());
                const first = editor.getModel() === null && from === null;
                editor.setModel(model);
                editor.updateOptions({readOnly: !model || !isScript(model) || (tab !== null && isExample(tab))});
                const view = tab === null ? undefined : views.get(tab);
                if (view) editor.restoreViewState(view);
                shownRef.current = model ? tab : null;
                setShown(shownRef.current);
                if (model && first) history.clear();
                if (model && !going) history.moved(place());
            }
            if (going) {
                whereRef.current = null;
                at(w.where);
                if (w.top !== undefined) editor.setScrollTop(w.top);
                history.moved(place());
            }
            moving = false;
            showNav();
        };
        goRef.current = (tab, where) => {
            if (where) whereRef.current = {tab, where};
            if (tab === shownRef.current) showRef.current?.(tab);
            else onOpenRef.current(tab);
        };
        stepRef.current = (back) => {
            // Where it is now, scrolled as it is now, for the way back here.
            if (shownRef.current !== null) history.settle(place());
            const p = back ? history.goBack() : history.goForward();
            if (p) {
                whereRef.current = {tab: p.file, where: {lineNumber: p.line, column: p.column}, top: p.top};
                if (p.file === shownRef.current) showRef.current?.(p.file);
                else onOpenRef.current(p.file);
            }
            showNav();
            editor.focus();
        };
        const cursor = editor.onDidChangeCursorPosition((e) => {
            if (moving) return;
            const R = monaco.editor.CursorChangeReason;
            const edited = [R.ContentFlush, R.Paste, R.Undo, R.Redo].includes(e.reason) || e.source === "modelChange";
            if (edited) history.settle(place());
            else history.moved(place());
            showNav();
        });
        editor.addCommand(monaco.KeyMod.Alt | monaco.KeyCode.LeftArrow, () => stepRef.current?.(true));
        editor.addCommand(monaco.KeyMod.Alt | monaco.KeyCode.RightArrow, () => stepRef.current?.(false));
        // Where the browser leaves it to the page: a browser's own tab otherwise.
        editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyW, () => {
            const tab = shownRef.current;
            if (tab !== null) closeRef.current(tab);
        });
        const scriptKey = editor.createContextKey("fastrscScript", false);
        scriptKeyRef.current = scriptKey;
        const runAction = editor.addAction({
            id: "fastrsc.runScript",
            label: "Run this file",
            precondition: "fastrscScript",
            contextMenuGroupId: "navigation",
            contextMenuOrder: 0,
            run: () => {
                const tab = shownRef.current;
                if (tab !== null) onRunScriptRef.current(tab);
            },
        });
        // The mouse's back and forward buttons, over the editor: its history, not the page's.
        const sideButton = (e: MouseEvent) => {
            if (e.button !== 3 && e.button !== 4) return;
            e.preventDefault();
            if (e.type === "mouseup") stepRef.current?.(e.button === 3);
        };
        host.addEventListener("mousedown", sideButton);
        host.addEventListener("mouseup", sideButton);
        // Ctrl-click into another file, the library or the API: its tab, opened.
        const opener = monaco.editor.registerEditorOpener({
            openCodeEditor: (source, resource, where) => {
                if (source !== editor) return false;
                const target = monaco.editor.getModel(resource);
                if (!target) return false;
                goRef.current?.(tabOf(target), where ?? undefined);
                return true;
            },
        });
        editorRef.current = editor;
        traceRef.current = editor.createDecorationsCollection();
        const notes = new NoteLayer(editor);
        notesRef.current = notes;
        const subs = subsRef.current;
        return () => {
            notes.dispose();
            opener.dispose();
            cursor.dispose();
            runAction.dispose();
            host.removeEventListener("mousedown", sideButton);
            host.removeEventListener("mouseup", sideButton);
            editor.dispose();
            for (const [path, sub] of subs) {
                sub.dispose();
                userModels.get(path)?.dispose();
                userModels.delete(path);
            }
            subs.clear();
            editorRef.current = null;
        };
        // The editor is made once; the files and the marks come in through the effects below.
    }, []);

    // The lab's files, the realm's API the one checked with; the tab shown keeps its place when its text is set again.
    useEffect(() => {
        const editor = editorRef.current;
        const tab = shownRef.current;
        if (editor?.getModel() && tab !== null) viewsRef.current.set(tab, editor.saveViewState());
        loadBuiltIns(realm);
    }, [realm]);

    // The files: a model each, its text the page's, put in as an edit; a model of a file gone, gone.
    useEffect(() => {
        const subs = subsRef.current;
        applyingRef.current = true;
        try {
            for (const [path, text] of files) {
                const model = userModels.get(path);
                if (!model) {
                    const m = monaco.editor.createModel(text, "typescript", uri(path));
                    userModels.set(path, m);
                    subs.set(
                        path,
                        m.onDidChangeContent(() => {
                            if (!applyingRef.current) onTextRef.current(path, m.getValue());
                        }),
                    );
                } else if (model.getValue() !== text) replaceText(model, text);
            }
            for (const [path, model] of userModels) {
                if (files.has(path)) continue;
                if (editorRef.current?.getModel() === model) editorRef.current.setModel(null);
                subs.get(path)?.dispose();
                subs.delete(path);
                viewsRef.current.delete(path);
                userModels.delete(path);
                model.dispose();
            }
        } finally {
            applyingRef.current = false;
        }
    }, [files]);

    // TypeScript's errors, once the files and the API have rested: only the latest check's, of the texts it checked.
    useEffect(() => {
        const n = ++checksRef.current;
        const timer = setTimeout(() => {
            void typeErrors().then((c) => {
                if (c && n === checksRef.current) onTypesRef.current({...c, realm});
            });
        }, CHECK_MS);
        return () => clearTimeout(timer);
    }, [files, realm]);

    // The tab picked, shown: again when its text is set again.
    useEffect(() => {
        showRef.current?.(active);
        scriptKeyRef.current?.set(active !== null && props.scripts.has(active));
    }, [active, files, realm, props.scripts]);
    const current = shown !== null && shown === active ? shown : null;

    const goTo = props.goTo ?? null;
    const go = useEffectEvent(() => {
        if (goTo) goRef.current?.(goTo.tab, new monaco.Range(goTo.line, 1, goTo.line + 1, 1));
    });
    // A new `n` is a new go; the same asked again is not.
    const goN = goTo?.n;
    useEffect(() => {
        if (goN !== undefined) go();
    }, [goN]);

    // The tab shown, scrolled to in the strip.
    useEffect(() => {
        const strip = stripRef.current;
        const tab = [...(strip?.children ?? [])].find((e) => e instanceof HTMLElement && e.dataset.tab === active);
        if (!strip || !(tab instanceof HTMLElement)) return;
        if (tab.offsetLeft < strip.scrollLeft) strip.scrollLeft = tab.offsetLeft;
        else if (tab.offsetLeft + tab.offsetWidth > strip.scrollLeft + strip.clientWidth)
            strip.scrollLeft = tab.offsetLeft + tab.offsetWidth - strip.clientWidth;
    }, [active, tabs]);

    // The bot compiler's errors, beside TypeScript's, on the files they are in.
    useEffect(() => {
        for (const [path, model] of userModels) {
            monaco.editor.setModelMarkers(
                model,
                "bot",
                errors
                    .filter((e) => e.file === path)
                    .map((e) => {
                        const from = model.getPositionAt(e.at);
                        const to = model.getPositionAt(Math.max(e.end, e.at + 1));
                        return {
                            severity: monaco.MarkerSeverity.Error,
                            message: e.message,
                            startLineNumber: from.lineNumber,
                            startColumn: from.column,
                            endLineNumber: to.lineNumber,
                            endColumn: to.column,
                        };
                    }),
            );
        }
    }, [errors, files]);

    useEffect(() => {
        const trace = traceRef.current;
        const notes = notesRef.current;
        if (!trace || !notes) return;
        // Marks are for the files of the program that ran, the library's too, each as the run had it; the API has none.
        const library = current === LIBRARY_TAB;
        const model = current === null ? null : modelOf(current);
        const file = program?.files.indexOf(library ? LIBRARY_MODULE : (current ?? "")) ?? -1;
        if (!model || !run || !program || file < 0 || program.sources[file] !== model.getValue()) {
            trace.clear();
            notes.clear();
            return;
        }
        const m = marksOn(model.getValue(), run, [], program, file);
        const at = (o: number) => model.getPositionAt(o);
        const range = (a: number, b: number) => {
            const p = at(a);
            const q = at(b);
            return new monaco.Range(p.lineNumber, p.column, q.lineNumber, q.column);
        };
        const decos: monaco.editor.IModelDeltaDecoration[] = m.tints
            .filter((x) => x.at < x.end)
            .map((x) => ({
                range: range(x.at, x.end),
                options: {inlineClassName: `tn-${x.cls}`, hoverMessage: x.hover ? {value: x.hover} : undefined},
            }));
        trace.set([...decos, ...costDecorations(m.costs)]);
        notes.set(model, m.notes);
    }, [run, program, files, current]);

    // The conflict's two sides, the folder's on the left, the page's editable on the right.
    const open = current !== null && files.has(current) ? current : null;
    const theirs = conflict?.theirs ?? null;
    const compare = theirs != null && comparing === theirs && open != null;
    useEffect(() => {
        const host = diffHostRef.current;
        const mine = open == null ? undefined : userModels.get(open);
        if (!compare || !host || !mine) return;
        const original = monaco.editor.createModel(theirs, "typescript", monaco.Uri.parse(`theirs:///${open}`));
        const diff = monaco.editor.createDiffEditor(host, {
            theme: "fastrsc",
            automaticLayout: true,
            originalEditable: false,
            renderSideBySide: true,
            minimap: {enabled: false},
            fontSize: 13,
            lineHeight: 20,
        });
        diff.setModel({original, modified: mine});
        return () => {
            diff.dispose();
            original.dispose();
        };
    }, [compare, theirs, open]);

    const resolve = (take: "mine" | "theirs") => {
        const model = open == null ? undefined : userModels.get(open);
        // Keeping mine, the folder's text goes into the file's undo first: Ctrl+Z brings it back.
        if (take === "mine" && model && theirs != null) {
            const mine = model.getValue();
            applyingRef.current = true;
            try {
                replaceText(model, theirs);
                replaceText(model, mine);
            } finally {
                applyingRef.current = false;
            }
        }
        props.onResolve(take);
    };

    return (
        <div className="bl-code" style={props.hidden ? {display: "none"} : undefined}>
            <nav className="bl-files" aria-label="Open files">
                <button
                    type="button"
                    className={`bl-tree-toggle${props.tree ? " on" : ""}`}
                    aria-label="Files"
                    aria-expanded={props.tree}
                    onClick={props.onTree}
                >
                    <PageIcon name="sidebar" />
                </button>
                <div
                    className="bl-tabstrip"
                    role="tablist"
                    ref={stripRef}
                    onWheel={(e) => {
                        e.currentTarget.scrollLeft += e.deltaY;
                    }}
                >
                    {tabs.map((t, i) => (
                        <div
                            key={t}
                            role="tab"
                            aria-selected={t === active}
                            data-tab={t}
                            className={`bl-tab${t === active ? " on" : ""}${dragged === t ? " dragged" : ""}${t === props.running ? " running" : ""}`}
                            draggable
                            onDragStart={(e) => {
                                setDragged(t);
                                e.dataTransfer.effectAllowed = "move";
                            }}
                            onDragEnd={() => setDragged(null)}
                            onDragOver={(e) => {
                                if (dragged !== null) e.preventDefault();
                            }}
                            onDrop={(e) => {
                                e.preventDefault();
                                if (dragged !== null && dragged !== t) props.onMove(dragged, i);
                                setDragged(null);
                            }}
                            onMouseDown={(e) => {
                                if (e.button === 1) e.preventDefault();
                            }}
                            onAuxClick={(e) => {
                                if (e.button === 1) props.onClose(t);
                            }}
                        >
                            <button type="button" className="bl-tab-name" onClick={() => props.onOpen(t)}>
                                {t}
                            </button>
                            <button
                                type="button"
                                className="bl-tab-close"
                                aria-label={`Close ${t}`}
                                onClick={() => props.onClose(t)}
                            >
                                ×
                            </button>
                        </div>
                    ))}
                </div>
                <span className="bl-steps">
                    <Tooltip content="Alt+←">
                        <button
                            type="button"
                            className="bl-step"
                            aria-label="Back"
                            disabled={!nav.back}
                            onClick={() => stepRef.current?.(true)}
                        >
                            ←
                        </button>
                    </Tooltip>
                    <Tooltip content="Alt+→">
                        <button
                            type="button"
                            className="bl-step"
                            aria-label="Forward"
                            disabled={!nav.forward}
                            onClick={() => stepRef.current?.(false)}
                        >
                            →
                        </button>
                    </Tooltip>
                </span>
                {open !== null && (
                    <button
                        type="button"
                        className="bl-format"
                        onClick={() => void editorRef.current?.getAction("editor.action.formatDocument")?.run()}
                    >
                        Format
                    </button>
                )}
            </nav>
            {open !== null && props.scripts.has(open) && open !== props.running && (
                <div className="bl-notrun">
                    <span>
                        Not running
                        {props.running !== null && (
                            <>
                                {" "}
                                · the run is <b>{props.running}</b>
                            </>
                        )}
                    </span>
                    <button type="button" className="bl-run-this" onClick={() => props.onRunScript(open)}>
                        <PageIcon name="play" size={14} />
                        Run this file
                    </button>
                </div>
            )}
            {conflict && open !== null && (
                <div className="bl-conflict" role="alert">
                    <span>
                        {theirs == null ? "Deleted" : "Changed"} {conflict.elsewhere}
                    </span>
                    {theirs != null && (
                        <button
                            type="button"
                            className={compare ? "on" : ""}
                            onClick={() => setComparing(compare ? null : theirs)}
                        >
                            Compare
                        </button>
                    )}
                    <button type="button" onClick={() => resolve("theirs")}>
                        {theirs == null ? "Delete" : "Take theirs"}
                    </button>
                    <button type="button" onClick={() => resolve("mine")}>
                        Keep mine
                    </button>
                </div>
            )}
            {/* monaco-component: Monaco scopes its theme colours to it, and draws its menus outside the editor. */}
            <div className="bl-monaco monaco-component" ref={hostAt} hidden={compare} />
            {active === null && !compare && <p className="bl-code-empty">No file open</p>}
            <DataTips root={tipRoot} />
            {compare && <div className="bl-monaco monaco-component" ref={diffHostRef} />}
        </div>
    );
}
