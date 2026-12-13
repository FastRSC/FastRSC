import * as monaco from "monaco-editor";
import {useEffect, useMemo, useRef, useState} from "react";
import {marksOn} from "./lang/code.ts";
import {formatScript} from "./lang/format.ts";
import {LIBRARY_MODULE} from "./lang/names.ts";
import type {Realm} from "./lang/api.ts";
import {codeFiles, type CodeFile} from "./lang/declarations.ts";
import {exportsOf, importEdit, importedFrom, type Export} from "./lang/imports.ts";
import type {Compiled, CompileError} from "./lang/ir.ts";
import type {TickResult} from "./lang/run.ts";
import {API_FILES, LIBRARY_ITEMS, LIBRARY_SOURCE} from "./scriptSources.ts";
import {Tooltip} from "@world3d";
import "./code.css";
import {History, type Place} from "./history.ts";
import EditorWorker from "monaco-editor/editor/editor.worker.js?worker";
import TsWorker from "monaco-editor/language/typescript/ts.worker.js?worker";

// Monaco's workers, bundled: left to itself, a built page's editor worker imports a path the bundle does not have. The
// scripts are TypeScript, the one language with a worker of its own here.
self.MonacoEnvironment = {
    getWorker: (_, label) => (label === "typescript" || label === "javascript" ? new TsWorker() : new EditorWorker()),
};

const LIBRARY_FILE = `node_modules/${LIBRARY_MODULE}/index.ts`;

/**
 * The files a script is checked with, read-only beside it: ctrl-click opens them. The API is built in, as the realm's
 * editor shows it; the library is the package a script imports, at its installed path.
 */
const filesFor = (realm: Realm) =>
    codeFiles(API_FILES, {name: LIBRARY_FILE, label: LIBRARY_MODULE, text: LIBRARY_SOURCE, tab: true}, realm);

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

function importHelp() {
    // Nothing to free: the actions are plain data.
    const dispose = () => undefined;
    const isScript = (model: monaco.editor.ITextModel) => model.uri.path === `/${SCRIPT}`;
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
const SCRIPT = "script.ts";

const uri = (name: string) => monaco.Uri.parse(`file:///${name}`);

/** The files' models: made once, their text the realm's after, and the script checked again against them. */
function load(files: readonly CodeFile[]) {
    let changed = false;
    for (const f of files) {
        const model = monaco.editor.getModel(uri(f.name));
        if (!model) monaco.editor.createModel(f.text, "typescript", uri(f.name));
        else if (model.getValue() !== f.text) {
            model.setValue(f.text);
            changed = true;
        }
    }
    if (changed) checkAgain();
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
            if (model.uri.path !== `/${SCRIPT}`) return [];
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

let ready = false;

/**
 * A script in Monaco, checked by TypeScript against the bot API and the scripts' own library: completions, hovers,
 * ctrl-click to a definition (the library and the API open beside it, read-only), and the bot compiler's errors too;
 * with the latest tick on it: each `if`'s condition tinted held or not, the steps passed ✓, the warnings ⚠,
 * and the step the tick ended in.
 */
export function CodePane(props: {
    text: string;
    onText?: (text: string) => void;
    errors: CompileError[];
    /** The tick to show, and the script and library it ran; null when it ran on other text than this. */
    run: TickResult | null;
    program: Compiled | null;
    library: Compiled | null;
    label: string;
    /** The realm the script runs in: the API is shown as its. */
    realm: Realm;
}) {
    const {text, errors, run, program, library: libraryProgram, realm} = props;
    const files = useMemo(() => filesFor(realm), [realm]);
    const hostRef = useRef<HTMLDivElement>(null);
    const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
    const scriptRef = useRef<monaco.editor.ITextModel | null>(null);
    const traceRef = useRef<monaco.editor.IEditorDecorationsCollection | null>(null);
    const onTextRef = useRef(props.onText);
    const [shown, setShown] = useState(SCRIPT);
    const historyRef = useRef(new History());
    const [nav, setNav] = useState({back: false, forward: false});
    /** Shows a file, at `where` if given; set up with the editor. */
    const goRef = useRef<((model: monaco.editor.ITextModel, where?: monaco.IRange | monaco.IPosition) => void) | null>(
        null,
    );
    /** Goes back or forward; set up with the editor. */
    const stepRef = useRef<((back: boolean) => void) | null>(null);

    useEffect(() => {
        onTextRef.current = props.onText;
    }, [props.onText]);

    useEffect(() => {
        const host = hostRef.current;
        if (!host) return;
        if (!ready) {
            setUp();
            ready = true;
        }
        const model = monaco.editor.getModel(uri(SCRIPT)) ?? monaco.editor.createModel(text, "typescript", uri(SCRIPT));
        model.setValue(text);
        const editor = monaco.editor.create(host, {
            model,
            theme: "fastrsc",
            ariaLabel: props.label,
            readOnly: props.onText == null,
            automaticLayout: true,
            fixedOverflowWidgets: true,
            fontFamily: getComputedStyle(host).getPropertyValue("--ov-mono") || "monospace",
            fontSize: 13,
            lineHeight: 20,
            tabSize: 4,
            insertSpaces: true,
            minimap: {enabled: false},
            scrollBeyondLastLine: false,
            padding: {top: 8, bottom: 8},
            renderLineHighlight: "all",
            stickyScroll: {enabled: false},
        });
        const sub = model.onDidChangeContent(() => onTextRef.current?.(model.getValue()));
        const history = historyRef.current;
        const views = new Map<monaco.editor.ITextModel, monaco.editor.ICodeEditorViewState | null>();
        const place = (): Place => {
            const p = editor.getPosition() ?? {lineNumber: 1, column: 1};
            return {file: editor.getModel()?.uri.path.slice(1) ?? SCRIPT, line: p.lineNumber, column: p.column};
        };
        const showNav = () => setNav({back: history.canBack, forward: history.canForward});
        // While the editor is moved here, its cursor moves are not the user's.
        let moving = false;
        const go = (target: monaco.editor.ITextModel, where?: monaco.IRange | monaco.IPosition) => {
            moving = true;
            const from = editor.getModel();
            if (target !== from) {
                if (from) views.set(from, editor.saveViewState());
                show(editor, target, onTextRef.current != null);
                const view = views.get(target);
                if (view) editor.restoreViewState(view);
                setShown(target.uri.path.slice(1));
            }
            if (where && "startLineNumber" in where) {
                editor.setSelection(where);
                editor.revealRangeInCenter(where);
            } else if (where) {
                editor.setPosition(where);
                editor.revealPositionInCenterIfOutsideViewport(where);
            }
            moving = false;
        };
        goRef.current = (target, where) => {
            go(target, where);
            history.moved(place());
            showNav();
        };
        stepRef.current = (back) => {
            const p = back ? history.goBack() : history.goForward();
            const target = p && monaco.editor.getModel(uri(p.file));
            if (target) go(target, {lineNumber: p.line, column: p.column});
            showNav();
            editor.focus();
        };
        history.clear();
        history.moved(place());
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
        // The mouse's back and forward buttons, over the editor: its history, not the page's.
        const sideButton = (e: MouseEvent) => {
            if (e.button !== 3 && e.button !== 4) return;
            e.preventDefault();
            if (e.type === "mouseup") stepRef.current?.(e.button === 3);
        };
        host.addEventListener("mousedown", sideButton);
        host.addEventListener("mouseup", sideButton);
        // Ctrl-click into the library or the API: shown in this editor, read-only.
        const opener = monaco.editor.registerEditorOpener({
            openCodeEditor: (source, resource, where) => {
                if (source !== editor) return false;
                const target = monaco.editor.getModel(resource);
                if (!target) return false;
                goRef.current?.(target, where ?? undefined);
                return true;
            },
        });
        editorRef.current = editor;
        scriptRef.current = model;
        traceRef.current = editor.createDecorationsCollection();
        return () => {
            opener.dispose();
            cursor.dispose();
            host.removeEventListener("mousedown", sideButton);
            host.removeEventListener("mouseup", sideButton);
            sub.dispose();
            editor.dispose();
            model.dispose();
            editorRef.current = null;
            scriptRef.current = null;
        };
        // The editor is made once; the text and the marks come in through the effects below.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    // The API as the realm's editor shows it.
    useEffect(() => load(files), [files]);

    // Text from outside (a template picked): the editor takes it.
    useEffect(() => {
        const model = scriptRef.current;
        if (!model || model.getValue() === text) return;
        model.setValue(text);
        historyRef.current.clear();
        setNav({back: false, forward: false});
    }, [text]);

    // The bot compiler's errors, beside TypeScript's.
    useEffect(() => {
        const model = scriptRef.current;
        if (!model) return;
        monaco.editor.setModelMarkers(
            model,
            "bot",
            errors.map((e) => {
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
    }, [errors]);

    useEffect(() => {
        const trace = traceRef.current;
        if (!trace) return;
        // Marks are for the script, while it is the text that ran, and for the library; the API has none.
        const library = shown === LIBRARY_FILE;
        const model = library ? monaco.editor.getModel(uri(LIBRARY_FILE)) : scriptRef.current;
        if (!model || (!library && (shown !== SCRIPT || model.getValue() !== text))) {
            trace.clear();
            return;
        }
        const m = marksOn(model.getValue(), run, [], library ? libraryProgram : program, library);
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
        for (const n of m.notes) {
            const line = n.line + 1;
            const end = model.getLineMaxColumn(line);
            decos.push({
                range: new monaco.Range(line, end, line, end),
                options: {
                    showIfCollapsed: true,
                    // The caret stays at the code's end, never past the note; the gap is in the note, so the caret
                    // stands against the code.
                    after: {
                        content: `\u00a0\u00a0${n.text}`,
                        inlineClassName: `bl-tracenote ${n.cls}`,
                        cursorStops: monaco.editor.InjectedTextCursorStops.Left,
                    },
                },
            });
        }
        trace.set(decos);
    }, [run, program, libraryProgram, text, shown]);

    const open = (name: string) => {
        const model = monaco.editor.getModel(uri(name));
        if (model) goRef.current?.(model);
    };

    return (
        <div className="bl-code">
            <nav className="bl-files" aria-label="Files">
                {[{name: SCRIPT, label: props.label}, ...files.filter((f) => f.tab || f.name === shown)].map((f) => (
                    <button
                        key={f.name}
                        type="button"
                        className={shown === f.name ? "on" : ""}
                        onClick={() => open(f.name)}
                    >
                        {f.label}
                    </button>
                ))}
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
                {props.onText && shown === SCRIPT && (
                    <button
                        type="button"
                        className="bl-format"
                        onClick={() => void editorRef.current?.getAction("editor.action.formatDocument")?.run()}
                    >
                        Format
                    </button>
                )}
            </nav>
            {/* monaco-component: Monaco scopes its theme colours to it, and draws its menus outside the editor. */}
            <div className="bl-monaco monaco-component" ref={hostRef} />
        </div>
    );
}

/** Shows `model` in the editor: the script editable when it is `editable`, the others read-only. */
function show(editor: monaco.editor.IStandaloneCodeEditor, model: monaco.editor.ITextModel, editable: boolean) {
    editor.setModel(model);
    editor.updateOptions({readOnly: !editable || model.uri.path !== `/${SCRIPT}`});
}
