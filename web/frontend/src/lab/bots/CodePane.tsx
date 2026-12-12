import * as monaco from "monaco-editor";
import {useEffect, useRef, useState} from "react";
import {marksOn} from "./lang/code.ts";
import {formatScript} from "./lang/format.ts";
import {BOT_MODULE, LIBRARY_MODULE} from "./lang/names.ts";
import {exportsOf, importEdit, importedFrom, type Export} from "./lang/imports.ts";
import type {Compiled, CompileError} from "./lang/ir.ts";
import type {TickResult} from "./lang/run.ts";
import {API_SOURCE, LIBRARY_ITEMS, LIBRARY_SOURCE, NAMES_SOURCE, SCRIPT_LIB_SOURCE} from "./scriptSources.ts";
import "./code.css";
import EditorWorker from "monaco-editor/editor/editor.worker.js?worker";
import TsWorker from "monaco-editor/language/typescript/ts.worker.js?worker";

// Monaco's workers, bundled: left to itself, a built page's editor worker imports a path the bundle does not have. The
// scripts are TypeScript, the one language with a worker of its own here.
self.MonacoEnvironment = {
    getWorker: (_, label) => (label === "typescript" || label === "javascript" ? new TsWorker() : new EditorWorker()),
};

const LIBRARY_FILE = `node_modules/${LIBRARY_MODULE}/index.ts`;

/**
 * The files a script is checked with, read-only beside it: ctrl-click opens them. The two modules are packages, as a
 * script's folder has them installed. The language's own library has a tab only while it is shown.
 */
const FILES = [
    {name: `node_modules/${BOT_MODULE}/index.d.ts`, label: BOT_MODULE, text: API_SOURCE, tab: true},
    {name: LIBRARY_FILE, label: LIBRARY_MODULE, text: LIBRARY_SOURCE, tab: true},
    {name: `node_modules/${BOT_MODULE}/language.d.ts`, label: "language.d.ts", text: SCRIPT_LIB_SOURCE, tab: false},
    {name: `node_modules/${BOT_MODULE}/names.d.ts`, label: "names.d.ts", text: NAMES_SOURCE, tab: false},
];

const EXPORTS = exportsOf(LIBRARY_ITEMS.map((f) => f.name));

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
                        : e.name === "bot"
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
    });
    ts.typescriptDefaults.setEagerModelSync(true);
    // Imports are fixed and code formatted by the lab's own providers: TypeScript's quick fixes offer the same imports
    // again, laid out wrongly, and its formatter is not Prettier.
    ts.typescriptDefaults.setModeConfiguration({
        ...ts.typescriptDefaults.modeConfiguration,
        codeActions: false,
        documentRangeFormattingEdits: false,
        onTypeFormattingEdits: false,
    });
    importHelp();
    monaco.languages.registerDocumentFormattingEditProvider("typescript", {
        async provideDocumentFormattingEdits(model) {
            if (model.uri.path !== `/${SCRIPT}`) return [];
            const text = model.getValue();
            // A script Prettier cannot parse stays as it is: its errors are marked already.
            const formatted = await formatScript(text, EXPORTS).catch(() => text);
            return formatted === text ? [] : [{range: model.getFullModelRange(), text: formatted}];
        },
    });
    for (const f of FILES)
        if (!monaco.editor.getModel(uri(f.name))) monaco.editor.createModel(f.text, "typescript", uri(f.name));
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
}) {
    const {text, errors, run, program, library: libraryProgram} = props;
    const hostRef = useRef<HTMLDivElement>(null);
    const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
    const scriptRef = useRef<monaco.editor.ITextModel | null>(null);
    const traceRef = useRef<monaco.editor.IEditorDecorationsCollection | null>(null);
    const onTextRef = useRef(props.onText);
    const [shown, setShown] = useState(SCRIPT);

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
        // Ctrl-click into the library or the API: shown in this editor, read-only.
        const opener = monaco.editor.registerEditorOpener({
            openCodeEditor: (source, resource, where) => {
                if (source !== editor) return false;
                const target = monaco.editor.getModel(resource);
                if (!target) return false;
                if (target !== editor.getModel()) {
                    show(editor, target, onTextRef.current != null);
                    setShown(resource.path.slice(1));
                }
                if (where && "startLineNumber" in where) {
                    editor.setSelection(where);
                    editor.revealRangeInCenter(where);
                } else if (where) {
                    editor.setPosition(where);
                    editor.revealPositionInCenter(where);
                }
                return true;
            },
        });
        editorRef.current = editor;
        scriptRef.current = model;
        traceRef.current = editor.createDecorationsCollection();
        return () => {
            opener.dispose();
            sub.dispose();
            editor.dispose();
            model.dispose();
            editorRef.current = null;
            scriptRef.current = null;
        };
        // The editor is made once; the text and the marks come in through the effects below.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    // Text from outside (a template picked): the editor takes it.
    useEffect(() => {
        const model = scriptRef.current;
        if (!model || model.getValue() === text) return;
        model.setValue(text);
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
            .map((x) => ({range: range(x.at, x.end), options: {inlineClassName: `tn-${x.cls}`}}));
        for (const h of m.hints) {
            const p = at(h.at);
            decos.push({
                range: new monaco.Range(p.lineNumber, p.column, p.lineNumber, p.column),
                options: {showIfCollapsed: true, after: {content: h.text, inlineClassName: `bl-hint ${h.cls}`}},
            });
        }
        for (const n of m.notes) {
            const line = n.line + 1;
            const end = model.getLineMaxColumn(line);
            decos.push({
                range: new monaco.Range(line, end, line, end),
                options: {showIfCollapsed: true, after: {content: n.text, inlineClassName: `bl-tracenote ${n.cls}`}},
            });
        }
        trace.set(decos);
    }, [run, program, libraryProgram, text, shown]);

    const open = (name: string) => {
        const editor = editorRef.current;
        const model = monaco.editor.getModel(uri(name));
        if (!editor || !model) return;
        show(editor, model, props.onText != null);
        setShown(name);
    };

    return (
        <div className="bl-code">
            <nav className="bl-files" aria-label="Files">
                {[{name: SCRIPT, label: props.label}, ...FILES.filter((f) => f.tab || f.name === shown)].map((f) => (
                    <button
                        key={f.name}
                        type="button"
                        className={shown === f.name ? "on" : ""}
                        onClick={() => open(f.name)}
                    >
                        {f.label}
                    </button>
                ))}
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
            <div className="bl-monaco" ref={hostRef} />
        </div>
    );
}

/** Shows `model` in the editor: the script editable when it is `editable`, the others read-only. */
function show(editor: monaco.editor.IStandaloneCodeEditor, model: monaco.editor.ITextModel, editable: boolean) {
    editor.setModel(model);
    editor.updateOptions({readOnly: !editable || model.uri.path !== `/${SCRIPT}`});
}
