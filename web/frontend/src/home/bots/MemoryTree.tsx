import {useState, type ReactNode} from "react";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {num} from "../numbers";
import type {MemEdit, MemNode, Step} from "./api";
import {
    KIND_LABEL,
    NEW_KINDS,
    SCALAR_KINDS,
    addEdit,
    childOf,
    deleteEdit,
    editorOf,
    isContainer,
    isScalar,
    nodesById,
    parseValue,
    scalarText,
    setEdit,
    sizeOf,
    stepTo,
    type NewKind,
} from "./logic";

const pathKey = (at: readonly Step[]) => JSON.stringify(at);

type Kinds = readonly {key: NewKind; label: string}[];

/** A value typed: its kind, and its text where the kind has one. */
function ValueInput({
    kinds,
    kind,
    text,
    onKind,
    onText,
    focus,
    label,
}: {
    kinds: Kinds;
    kind: NewKind;
    text: string;
    onKind: (k: NewKind) => void;
    onText: (t: string) => void;
    focus: boolean;
    label: string;
}) {
    return (
        <>
            <label className="field select-field mt-kind">
                <select aria-label={`${label} kind`} value={kind} onChange={(e) => onKind(e.target.value as NewKind)}>
                    {kinds.map((k) => (
                        <option key={k.key} value={k.key}>
                            {k.label}
                        </option>
                    ))}
                </select>
                <Icon name="chev" />
            </label>
            {kind === "bool" ? (
                <label className="field select-field mt-kind">
                    <select
                        aria-label={label}
                        value={text === "true" ? "true" : "false"}
                        onChange={(e) => onText(e.target.value)}
                    >
                        <option value="true">true</option>
                        <option value="false">false</option>
                    </select>
                    <Icon name="chev" />
                </label>
            ) : kind === "text" || kind === "num" ? (
                <label className="field mt-text">
                    <input
                        aria-label={label}
                        value={text}
                        spellCheck={false}
                        autoComplete="off"
                        inputMode={kind === "num" ? "decimal" : undefined}
                        ref={(el) => {
                            if (focus && el && document.activeElement !== el && !el.dataset.focused) {
                                el.dataset.focused = "1";
                                el.focus();
                            }
                        }}
                        onChange={(e) => onText(e.target.value)}
                    />
                </label>
            ) : null}
        </>
    );
}

/** An editor of one value, a key before it where `keyField` asks one: Enter or Save sends it, Escape leaves it. */
function ValueEditor({
    kinds,
    start,
    keyField,
    onSave,
    onCancel,
}: {
    kinds: Kinds;
    start: {kind: NewKind; text: string};
    /** An object's field's name (`text`), or a Map's key (`scalar`). */
    keyField?: "text" | "scalar";
    onSave: (value: MemNode, key: MemNode | null) => void;
    onCancel: () => void;
}) {
    const [kind, setKind] = useState(start.kind);
    const [text, setText] = useState(start.text);
    const [keyKind, setKeyKind] = useState<NewKind>("text");
    const [keyText, setKeyText] = useState("");
    const value = parseValue(kind, text);
    const key = keyField == null ? null : parseValue(keyField === "text" ? "text" : keyKind, keyText);
    const ok = value != null && (keyField == null || (key != null && (keyField !== "text" || keyText !== "")));
    return (
        <form
            className="mt-editor"
            onSubmit={(e) => {
                e.preventDefault();
                if (ok) onSave(value, key);
            }}
            onKeyDown={(e) => {
                if (e.key === "Escape") {
                    e.stopPropagation();
                    onCancel();
                }
            }}
        >
            {keyField === "text" && (
                <label className="field mt-text mt-keyin">
                    <input
                        aria-label="Key"
                        placeholder="Key"
                        value={keyText}
                        spellCheck={false}
                        autoComplete="off"
                        ref={(el) => {
                            if (el && !el.dataset.focused) {
                                el.dataset.focused = "1";
                                el.focus();
                            }
                        }}
                        onChange={(e) => setKeyText(e.target.value)}
                    />
                </label>
            )}
            {keyField === "scalar" && (
                <ValueInput
                    kinds={SCALAR_KINDS}
                    kind={keyKind}
                    text={keyText}
                    onKind={setKeyKind}
                    onText={setKeyText}
                    focus
                    label="Key"
                />
            )}
            {keyField != null && <span className="mt-arrow muted">→</span>}
            <ValueInput
                kinds={kinds}
                kind={kind}
                text={text}
                onKind={setKind}
                onText={setText}
                focus={keyField == null}
                label="Value"
            />
            <button type="submit" className="btn sm primary" disabled={!ok}>
                <Icon name="check" />
                Save
            </button>
            <button type="button" className="btn sm ghost" onClick={onCancel}>
                Cancel
            </button>
        </form>
    );
}

/** What a row is open for: its value replaced, or an item added to it ("root" the store's own). */
type Open = {at: string; what: "set" | "add"} | null;

/** A row's label: an object's key, a list's index, a Map's key or a Set's member's dot. */
function labelOf(parent: MemNode, i: number): ReactNode {
    if (parent.t === "obj") return <span className="mt-key">{parent.items[i][0]}</span>;
    if (parent.t === "map") return <span className="mt-key mt-mapkey">{scalarText(parent.items[i][0])}</span>;
    if (parent.t === "set") return <span className="mt-key muted">·</span>;
    return <span className="mt-key mt-index num">{i}</span>;
}

/** A container's summary: its kind and how many items. */
const summary = (n: MemNode): string => `${KIND_LABEL[n.t]} ${num(sizeOf(n))}`;

/** How far in a row is, px. */
const indent = (depth: number) => 8 + depth * 18;

/**
 * A store's tree, each container opened by a click on its row; with `onEdit`, each value edited in place, an item
 * deleted or added, every change one edit sent as it is made. The user store's root values (`tree.sizes`) show their
 * bytes against `valueMost`.
 */
export function MemoryTree({
    tree,
    onEdit,
    busy,
    valueMost,
}: {
    tree: MemNode;
    onEdit: ((edit: MemEdit) => void) | null;
    busy: boolean;
    valueMost: number;
}) {
    const [opened, setOpened] = useState<ReadonlySet<string>>(() => new Set());
    const [open, setOpen] = useState<Open>(null);
    const byId = nodesById(tree);
    const toggle = (k: string) =>
        setOpened((s) => {
            const n = new Set(s);
            if (n.has(k)) n.delete(k);
            else n.add(k);
            return n;
        });
    const edit = (e: MemEdit) => {
        setOpen(null);
        onEdit?.(e);
    };
    const sizes = tree.t === "obj" ? tree.sizes : undefined;
    const rows: ReactNode[] = [];

    /** The row adding an item to container `node` at `path`. */
    const adder = (node: MemNode, path: Step[], k: string, depth: number) => (
        <div key={`${k}:add`} className="mt-row editing" style={{paddingLeft: indent(depth) + 22}}>
            <ValueEditor
                kinds={node.t === "set" ? SCALAR_KINDS : NEW_KINDS}
                start={{kind: "text", text: ""}}
                keyField={node.t === "obj" ? "text" : node.t === "map" ? "scalar" : undefined}
                onSave={(v, key) => {
                    if (node.t === "obj" && key?.t === "text") edit(setEdit([...path, {key: key.v}], v));
                    else if (node.t === "map" && key) edit(setEdit([...path, {entry: key}], v));
                    else edit(addEdit(path, v));
                }}
                onCancel={() => setOpen(null)}
            />
        </div>
    );

    const walk = (parent: MemNode, at: Step[], depth: number) => {
        const n = isContainer(parent) ? parent.items.length : 0;
        for (let i = 0; i < n; i++) {
            const node = childOf(parent, i);
            const path = [...at, stepTo(parent, i)];
            const k = pathKey(path);
            const target = node.t === "ref" ? (byId.get(node.id) ?? null) : null;
            const container = isContainer(node);
            const isOpen = container && opened.has(k);
            const editing = open?.at === k && open.what === "set";
            // A Set's member is taken out or put in, never written over.
            const settable = onEdit != null && parent.t !== "set";
            const size = depth === 0 && sizes ? sizes[i] : undefined;
            rows.push(
                <div
                    key={k}
                    className={"mt-row" + (editing ? " editing" : "")}
                    style={{paddingLeft: indent(depth)}}
                    role="treeitem"
                    aria-level={depth + 1}
                    aria-expanded={container ? isOpen : undefined}
                >
                    {container ? (
                        <button
                            type="button"
                            className={"mt-chev" + (isOpen ? " on" : "")}
                            aria-label={isOpen ? "Close" : "Open"}
                            onClick={() => toggle(k)}
                        >
                            <Icon name="chev" size={12} />
                        </button>
                    ) : (
                        <span className="mt-chev" />
                    )}
                    {labelOf(parent, i)}
                    {editing ? (
                        <ValueEditor
                            kinds={NEW_KINDS}
                            start={isScalar(node) ? editorOf(node) : {kind: "text", text: ""}}
                            onSave={(v) => edit(setEdit(path, v))}
                            onCancel={() => setOpen(null)}
                        />
                    ) : container ? (
                        <button type="button" className="mt-summary" onClick={() => toggle(k)}>
                            {summary(node)}
                        </button>
                    ) : node.t === "ref" ? (
                        <span className="mt-ref">
                            <span className="mt-ref-tag">ref</span>
                            {target ? summary(target) : `#${node.id}`}
                        </span>
                    ) : node.t === "deep" ? (
                        <span className="mt-deep muted">…</span>
                    ) : settable && node.t !== "def" ? (
                        <button
                            type="button"
                            className={`mt-value ${node.t}`}
                            disabled={busy}
                            onClick={() => setOpen({at: k, what: "set"})}
                        >
                            {scalarText(node)}
                        </button>
                    ) : (
                        <span className={`mt-value ${node.t}`}>{scalarText(node)}</span>
                    )}
                    <span className="spacer" />
                    {size != null && (
                        <span className={"mt-size num" + (size > valueMost * 0.9 ? " bad" : " muted")}>
                            {num(size)} B
                        </span>
                    )}
                    {onEdit && !editing && (
                        <span className="mt-acts">
                            {container && (
                                <button
                                    type="button"
                                    className="btn ghost sm icon"
                                    aria-label="Add"
                                    disabled={busy}
                                    onClick={() => {
                                        setOpened((s) => new Set(s).add(k));
                                        setOpen({at: k, what: "add"});
                                    }}
                                >
                                    <Icon name="plus" />
                                </button>
                            )}
                            {settable && !isScalar(node) && (
                                <button
                                    type="button"
                                    className="btn ghost sm icon"
                                    aria-label="Replace"
                                    disabled={busy}
                                    onClick={() => setOpen({at: k, what: "set"})}
                                >
                                    <EditIcon />
                                </button>
                            )}
                            <button
                                type="button"
                                className="btn ghost sm icon"
                                aria-label="Delete"
                                disabled={busy}
                                onClick={() => edit(deleteEdit(path))}
                            >
                                <Icon name="x" />
                            </button>
                        </span>
                    )}
                </div>,
            );
            if (isOpen) {
                walk(node, path, depth + 1);
                if (open?.at === k && open.what === "add") rows.push(adder(node, path, k, depth + 1));
                else if (sizeOf(node) === 0) {
                    rows.push(
                        <div
                            key={`${k}:empty`}
                            className="mt-row mt-empty muted"
                            style={{paddingLeft: indent(depth + 1) + 22}}
                        >
                            empty
                        </div>,
                    );
                }
            }
        }
    };
    walk(tree, [], 0);

    const rootAdding = open?.at === "root";
    return (
        <div className="mt-tree" role="tree" aria-label="Memory">
            {rows}
            {sizeOf(tree) === 0 && !rootAdding && <div className="mt-row mt-empty muted">empty</div>}
            {onEdit &&
                (rootAdding ? (
                    adder(tree, [], "root", 0)
                ) : (
                    <div className="mt-row mt-foot">
                        <button
                            type="button"
                            className="btn ghost sm"
                            disabled={busy}
                            onClick={() => setOpen({at: "root", what: "add"})}
                        >
                            <Icon name="plus" />
                            Key
                        </button>
                    </div>
                ))}
        </div>
    );
}

function EditIcon() {
    return (
        <svg className="ov-i" width={14} height={14} viewBox="0 0 16 16" aria-hidden>
            <path
                d="M3 13l1-3.5L10.5 3 13 5.5 6.5 12zM9.5 4l2.5 2.5"
                fill="none"
                stroke="currentColor"
                strokeWidth={1.4}
                strokeLinejoin="round"
            />
        </svg>
    );
}
