import {type DragEvent, type KeyboardEvent, memo, type ReactNode, useEffect, useMemo, useRef, useState} from "react";
import {Tooltip} from "@rsc-map-renderer/world3d";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {EXAMPLES, isExample} from "./examples.ts";
import type {SyncState} from "./account.ts";
import {isFile, isPath} from "./folder.ts";

/** A folder of the tree, and what it holds. */
interface Dir {
    path: string;
    dirs: Dir[];
    files: string[];
}

const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);
const parentOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf("/")));
/** The folders a path is in, outermost first. */
const parentsOf = (path: string): string[] =>
    path
        .split("/")
        .slice(0, -1)
        .map((_, i, parts) => parts.slice(0, i + 1).join("/"));
const under = (path: string, dir: string) => dir !== "" && (path === dir || path.startsWith(`${dir}/`));
const join = (dir: string, name: string) => (dir === "" ? name : `${dir}/${name}`);
const byName = (a: string, b: string) => a.localeCompare(b, undefined, {sensitivity: "base", numeric: true});

function treeOf(files: readonly string[], dirs: readonly string[]): Dir {
    const root: Dir = {path: "", dirs: [], files: []};
    const all = new Map<string, Dir>([["", root]]);
    const dir = (path: string): Dir => {
        const known = all.get(path);
        if (known) return known;
        const d: Dir = {path, dirs: [], files: []};
        all.set(path, d);
        dir(parentOf(path)).dirs.push(d);
        return d;
    };
    for (const d of dirs) dir(d);
    for (const f of files) dir(parentOf(f)).files.push(f);
    for (const d of all.values()) {
        d.dirs.sort((a, b) => byName(nameOf(a.path), nameOf(b.path)));
        d.files.sort((a, b) => byName(nameOf(a), nameOf(b)));
    }
    return root;
}

/** What the tree is asking a name for: a new file or folder in `dir`, or a new name for `path`. */
type Naming = {k: "file" | "folder"; dir: string} | {k: "rename"; path: string};

/** What a file is, as its icon shows: a script (a file with `scriptConfig`), a library file, or the API's declarations. */
type Kind = "script" | "lib" | "api";
const KIND_LETTER: Record<Kind, string> = {script: "S", lib: "L", api: "D"};

function KindIcon({kind}: {kind: Kind}) {
    return (
        <span className={`bl-tree-kind ${kind}`} data-kind={kind} aria-hidden="true">
            {KIND_LETTER[kind]}
        </span>
    );
}

/** The folder of the lab's own files, at the tree's top. */
const BUILT_IN_DIR = "@fastrsc";
const isBuiltIn = (path: string) => path === BUILT_IN_DIR || path.startsWith(`${BUILT_IN_DIR}/`);

/**
 * The person's files as a tree, as an editor's explorer shows them: the lab's own files first, read-only in their
 * folder, the API's packages folders of their own, closed at first; then folders, each opened or closed; each file's
 * icon saying whether it is a script or a library file, the script running marked; a click opening a file; new files
 * and folders, renaming (F2), deleting (Delete, asked once), and dragging a file or folder into another. The examples
 * come after the lab's own files, read-only in their folder: each is opened and run as it is, or copied.
 */
export const FileTree = memo(function FileTree(props: {
    /** Folded away: its folders and selection kept for when it shows again. */
    hidden: boolean;
    files: readonly string[];
    dirs: readonly string[];
    open: string | null;
    running: string | null;
    runnable: ReadonlySet<string>;
    /** The lab's own files, by their tabs' names ("@fastrsc/radium/bot.d.ts"), and which is the library. */
    builtIns: readonly string[];
    library: string;
    conflicts: ReadonlySet<string>;
    /** The files' sync with the user's account; null signed out, the files this browser's alone. */
    sync?: SyncState | null;
    /** Where the files are kept, said in place of the sync's state: a folder on disk the page's server reads. */
    kept?: string;
    /** Whose a conflict's copy is: the page's own, or the account's. */
    copyIs?: string;
    /** A sync conflict's note put away, by its copy. */
    onDismiss?: (copy: string) => void;
    error: string | null;
    onOpen: (path: string) => void;
    onCreate: (path: string, folder: boolean) => Promise<void>;
    onRename: (from: string, to: string) => Promise<void>;
    onDelete: (path: string) => Promise<void>;
    /** An example copied into the person's files. */
    onCopy: (path: string) => Promise<void>;
}) {
    const tree = useMemo(
        () =>
            treeOf(
                props.files.filter((f) => !isExample(f)),
                props.dirs.filter((d) => !isExample(d)),
            ),
        [props.files, props.dirs],
    );
    const examples = useMemo(() => props.files.filter(isExample).sort(byName), [props.files]);
    const builtInTree = useMemo(() => treeOf(props.builtIns, []), [props.builtIns]);
    // The lab's folders inside its own start closed: the packages' files are many.
    const [closed, setClosed] = useState<ReadonlySet<string>>(
        () => new Set(props.builtIns.flatMap((f) => parentsOf(f).filter((d) => d !== BUILT_IN_DIR))),
    );
    const [selected, setSelected] = useState<string | null>(null);
    const [naming, setNaming] = useState<Naming | null>(null);
    const [deleting, setDeleting] = useState<string | null>(null);
    const [dropOn, setDropOn] = useState<string | null>(null);
    const [failed, setFailed] = useState<string | null>(null);
    const [dragged, setDragged] = useState<string | null>(null);
    const isDir = (path: string) => props.dirs.includes(path);
    /** The folder a new file goes in: the one selected, or the selected file's; never the lab's, nor the examples'. */
    const target = () =>
        selected == null || isBuiltIn(selected) || isExample(selected)
            ? ""
            : isDir(selected)
              ? selected
              : parentOf(selected);
    /** A folder opened where it is closed, closed where it is open. */
    const toggle = (path: string, open: boolean) =>
        setClosed((c) => {
            const n = new Set(c);
            if (open) n.add(path);
            else n.delete(path);
            return n;
        });

    /** A name asked for in `dir`, which opens to show where it goes. */
    const ask = (k: "file" | "folder") => {
        const dir = target();
        setClosed((c) => new Set([...c].filter((d) => !under(dir, d))));
        setNaming({k, dir});
    };

    const act = (work: Promise<void>) =>
        void work.then(
            () => setFailed(null),
            (e: unknown) => setFailed(e instanceof Error ? e.message : String(e)),
        );

    const named = (n: Naming, typed: string) => {
        setNaming(null);
        const name = typed.trim();
        if (name === "") return;
        if (n.k === "rename") {
            const to = join(parentOf(n.path), isDir(n.path) || name.endsWith(".ts") ? name : `${name}.ts`);
            if (to === n.path) return;
            if (!isPath(to) || (!isDir(n.path) && !isFile(to))) setFailed(`Not a name: ${name}`);
            else act(props.onRename(n.path, to));
            return;
        }
        const path = join(n.dir, n.k === "file" && !name.endsWith(".ts") ? `${name}.ts` : name);
        if (!isPath(path) || (n.k === "file" && !isFile(path))) {
            setFailed(`Not a name: ${name}`);
            return;
        }
        act(props.onCreate(path, n.k === "folder"));
    };

    const move = (from: string, dir: string) => {
        const to = join(dir, nameOf(from));
        if (to === from || dir === from || dir.startsWith(`${from}/`)) return;
        act(props.onRename(from, to));
    };
    const drop = (dir: string) => ({
        onDragOver: (e: DragEvent) => {
            if (dragged == null) return;
            e.preventDefault();
            e.stopPropagation();
            setDropOn(dir);
        },
        onDragLeave: () => setDropOn((d) => (d === dir ? null : d)),
        onDrop: (e: DragEvent) => {
            e.preventDefault();
            e.stopPropagation();
            setDropOn(null);
            const from = dragged;
            setDragged(null);
            if (from != null) move(from, dir);
        },
    });

    const keys = (path: string) => (e: KeyboardEvent) => {
        if (e.key === "Enter" && !isDir(path)) {
            e.preventDefault();
            props.onOpen(path);
        } else if (e.key === "F2") {
            e.preventDefault();
            setNaming({k: "rename", path});
        } else if (e.key === "Delete") {
            e.preventDefault();
            setDeleting(path);
        }
    };

    const input = (n: Naming, initial: string, depth: number, key: string) => (
        <li key={key} className="bl-tree-row naming" style={{paddingLeft: indent(depth)}}>
            <NameInput
                initial={initial}
                label={n.k === "rename" ? `New name of ${nameOf(n.path)}` : n.k === "file" ? "New file" : "New folder"}
                done={(typed) => (typed == null ? setNaming(null) : named(n, typed))}
            />
        </li>
    );

    const asking = (path: string, depth: number) => (
        <li key={path} className="bl-tree-row asking" style={{paddingLeft: indent(depth)}}>
            <span className="bl-tree-name">Delete {nameOf(path)}?</span>
            <button
                type="button"
                className="bl-tree-danger"
                onClick={() => {
                    setDeleting(null);
                    act(props.onDelete(path));
                }}
            >
                Delete
            </button>
            <button type="button" onClick={() => setDeleting(null)}>
                Cancel
            </button>
        </li>
    );

    const rows = (d: Dir, depth: number): ReactNode[] => [
        ...(naming?.k === "folder" && naming.dir === d.path ? [input(naming, "", depth, "new folder")] : []),
        ...d.dirs.flatMap((sub) => {
            const open = !closed.has(sub.path);
            if (naming?.k === "rename" && naming.path === sub.path)
                return [input(naming, nameOf(sub.path), depth, sub.path)];
            if (deleting === sub.path) return [asking(sub.path, depth)];
            return [
                <li
                    key={sub.path}
                    className={`bl-tree-row dir${selected === sub.path ? " selected" : ""}${dropOn === sub.path ? " drop" : ""}`}
                    style={{paddingLeft: indent(depth)}}
                    draggable
                    onDragEnd={() => setDragged(null)}
                    tabIndex={0}
                    role="treeitem"
                    aria-expanded={open}
                    aria-selected={selected === sub.path}
                    data-path={sub.path}
                    onDragStart={(e) => {
                        setDragged(sub.path);
                        e.dataTransfer.effectAllowed = "move";
                    }}
                    onClick={() => {
                        setSelected(sub.path);
                        toggle(sub.path, open);
                    }}
                    onKeyDown={keys(sub.path)}
                    {...drop(sub.path)}
                >
                    <span className="bl-tree-icon" aria-hidden="true">
                        {open ? "▾" : "▸"}
                    </span>
                    <span className="bl-tree-name">{nameOf(sub.path)}</span>
                </li>,
                ...(open ? rows(sub, depth + 1) : []),
            ];
        }),
        ...(naming?.k === "file" && naming.dir === d.path ? [input(naming, "", depth, "new file")] : []),
        ...d.files.map((f) => {
            if (naming?.k === "rename" && naming.path === f) return input(naming, nameOf(f), depth, f);
            if (deleting === f) return asking(f, depth);
            const script = props.runnable.has(f);
            return (
                <li
                    key={f}
                    className={[
                        "bl-tree-row",
                        "file",
                        script ? "script" : "lib",
                        props.open === f ? "on" : "",
                        selected === f ? "selected" : "",
                        props.running === f ? "running" : "",
                        props.conflicts.has(f) ? "conflict" : "",
                    ].join(" ")}
                    style={{paddingLeft: indent(depth)}}
                    draggable
                    onDragEnd={() => setDragged(null)}
                    tabIndex={0}
                    role="treeitem"
                    aria-selected={selected === f}
                    data-path={f}
                    onDragStart={(e) => {
                        setDragged(f);
                        e.dataTransfer.effectAllowed = "move";
                    }}
                    onClick={() => {
                        setSelected(f);
                        props.onOpen(f);
                    }}
                    onKeyDown={keys(f)}
                    {...drop(parentOf(f))}
                >
                    <KindIcon kind={script ? "script" : "lib"} />
                    <span className="bl-tree-name">{nameOf(f)}</span>
                    {props.running === f && <span className="bl-tree-dot" aria-label="Running" />}
                    <FileSync path={f} sync={props.sync ?? null} />
                </li>
            );
        }),
    ];

    /** The lab's own files: read-only, neither renamed, deleted nor dragged. */
    const builtIns = (d: Dir, depth: number): ReactNode[] => [
        ...d.dirs.flatMap((sub) => {
            const open = !closed.has(sub.path);
            return [
                <li
                    key={sub.path}
                    className={`bl-tree-row dir builtin${selected === sub.path ? " selected" : ""}`}
                    style={{paddingLeft: indent(depth)}}
                    tabIndex={0}
                    role="treeitem"
                    aria-expanded={open}
                    aria-selected={selected === sub.path}
                    data-path={sub.path}
                    onClick={() => {
                        setSelected(sub.path);
                        toggle(sub.path, open);
                    }}
                >
                    <span className="bl-tree-icon" aria-hidden="true">
                        {open ? "▾" : "▸"}
                    </span>
                    <span className="bl-tree-name">{nameOf(sub.path)}</span>
                </li>,
                ...(open ? builtIns(sub, depth + 1) : []),
            ];
        }),
        ...d.files.map((f) => (
            <li
                key={f}
                className={`bl-tree-row file builtin${props.open === f ? " on" : ""}${selected === f ? " selected" : ""}`}
                style={{paddingLeft: indent(depth)}}
                tabIndex={0}
                role="treeitem"
                aria-selected={selected === f}
                aria-readonly="true"
                data-path={f}
                onClick={() => {
                    setSelected(f);
                    props.onOpen(f);
                }}
                onKeyDown={(e) => {
                    if (e.key === "Enter") props.onOpen(f);
                }}
            >
                <KindIcon kind={f === props.library ? "lib" : "api"} />
                <span className="bl-tree-name">{nameOf(f)}</span>
            </li>
        )),
    ];

    /** The examples: read-only, neither renamed, deleted nor dragged; each opened, run or copied. */
    const exampleRows = (): ReactNode[] => {
        if (examples.length === 0) return [];
        const open = !closed.has(EXAMPLES);
        return [
            <li
                key={EXAMPLES}
                className={`bl-tree-row dir builtin${selected === EXAMPLES ? " selected" : ""}`}
                style={{paddingLeft: indent(0)}}
                tabIndex={0}
                role="treeitem"
                aria-expanded={open}
                aria-selected={selected === EXAMPLES}
                data-path={EXAMPLES}
                onClick={() => {
                    setSelected(EXAMPLES);
                    toggle(EXAMPLES, open);
                }}
            >
                <span className="bl-tree-icon" aria-hidden="true">
                    {open ? "▾" : "▸"}
                </span>
                <span className="bl-tree-name">{EXAMPLES}</span>
            </li>,
            ...(open
                ? examples.map((f) => {
                      const script = props.runnable.has(f);
                      return (
                          <li
                              key={f}
                              className={[
                                  "bl-tree-row",
                                  "file",
                                  "builtin",
                                  script ? "script" : "lib",
                                  props.open === f ? "on" : "",
                                  selected === f ? "selected" : "",
                                  props.running === f ? "running" : "",
                              ].join(" ")}
                              style={{paddingLeft: indent(1)}}
                              tabIndex={0}
                              role="treeitem"
                              aria-selected={selected === f}
                              aria-readonly="true"
                              data-path={f}
                              onClick={() => {
                                  setSelected(f);
                                  props.onOpen(f);
                              }}
                              onKeyDown={(e) => {
                                  if (e.key === "Enter") props.onOpen(f);
                              }}
                          >
                              <KindIcon kind={script ? "script" : "lib"} />
                              <span className="bl-tree-name">{nameOf(f)}</span>
                              {props.running === f && <span className="bl-tree-dot" aria-label="Running" />}
                          </li>
                      );
                  })
                : []),
        ];
    };

    // The lab's own files and the examples are neither renamed nor deleted; an example is copied.
    const selectedRow = selected !== null && (isBuiltIn(selected) || isExample(selected)) ? null : selected;
    const copied = selected !== null && examples.includes(selected) ? selected : null;
    return (
        <aside className="bl-tree" aria-label="Files" hidden={props.hidden}>
            <div className="bl-tree-head">
                <button type="button" onClick={() => ask("file")}>
                    + File
                </button>
                <button type="button" onClick={() => ask("folder")}>
                    + Folder
                </button>
            </div>
            <ul
                className={`bl-tree-list${dropOn === "" ? " drop" : ""}`}
                role="tree"
                onClick={(e) => {
                    if (e.target === e.currentTarget) setSelected(null);
                }}
                {...drop("")}
            >
                {builtIns(builtInTree, 0)}
                {exampleRows()}
                {rows(tree, 0)}
            </ul>
            {selectedRow != null && naming == null && deleting == null && (
                <div className="bl-tree-acts">
                    <button type="button" onClick={() => setNaming({k: "rename", path: selectedRow})}>
                        Rename
                    </button>
                    <button type="button" onClick={() => setDeleting(selectedRow)}>
                        Delete
                    </button>
                </div>
            )}
            {copied != null && naming == null && (
                <div className="bl-tree-acts">
                    <button type="button" onClick={() => act(props.onCopy(copied))}>
                        Copy
                    </button>
                </div>
            )}
            {props.sync?.conflicts.map((c) => (
                <div key={c.copy} className="bl-tree-note" role="alert">
                    <span>
                        {nameOf(c.path)} changed elsewhere: {props.copyIs ?? "yours"} is{" "}
                        <button type="button" className="bl-tree-link" onClick={() => props.onOpen(c.copy)}>
                            {nameOf(c.copy)}
                        </button>
                    </span>
                    {props.onDismiss && (
                        <button
                            type="button"
                            className="bl-tree-x"
                            aria-label="Dismiss"
                            onClick={() => props.onDismiss?.(c.copy)}
                        >
                            <Icon name="x" />
                        </button>
                    )}
                </div>
            ))}
            {(failed ?? props.error) != null && (
                <p className="bl-tree-error" role="alert">
                    {failed ?? props.error}
                </p>
            )}
            <div className="bl-tree-foot">
                {props.kept !== undefined ? (
                    <span className="bl-sync local" role="status">
                        {props.kept}
                    </span>
                ) : (
                    <SyncChip sync={props.sync ?? null} />
                )}
            </div>
        </aside>
    );
});

/** The files' state with the account, beside the tree's name: where they are kept, and whether all are there. */
function SyncChip({sync}: {sync: SyncState | null}) {
    const [cls, text] =
        sync === null
            ? ["local", "This browser"]
            : sync.state === "out"
              ? ["out", "Signed out"]
              : sync.state === "offline"
                ? ["offline", "Offline"]
                : sync.refused.size > 0
                  ? ["out", "Not saved"]
                  : sync.state === "saving"
                    ? ["saving", "Saving"]
                    : ["synced", "Saved"];
    return (
        <span className={`bl-sync ${cls}`} role="status">
            {cls === "synced" && <Icon name="check" size={12} />}
            {text}
        </span>
    );
}

/** A file's own state with the account, where it is not there as it is here: still to go, or refused and why. */
function FileSync({path, sync}: {path: string; sync: SyncState | null}) {
    const why = sync?.refused.get(path);
    if (why !== undefined)
        return (
            <Tooltip content={why}>
                <span className="bl-tree-sync refused" role="img" aria-label={`Not saved: ${why}`} />
            </Tooltip>
        );
    if (sync?.pending.has(path)) return <span className="bl-tree-sync pending" role="img" aria-label="Saving" />;
    return null;
}

// A row's icon and the gap after it: a child's icon starts where its folder's name does.
const indent = (depth: number) => `${String(4 + depth * 18)}px`;

/** A name typed in place: Enter or leaving it takes it, Escape drops it. */
function NameInput({initial, label, done}: {initial: string; label: string; done: (typed: string | null) => void}) {
    const ref = useRef<HTMLInputElement>(null);
    const endedRef = useRef(false);
    useEffect(() => {
        const el = ref.current;
        if (!el) return;
        el.focus();
        // The name without its extension selected, as an editor does.
        el.setSelectionRange(0, initial.endsWith(".ts") ? initial.length - 3 : initial.length);
    }, [initial]);
    const end = (typed: string | null) => {
        if (endedRef.current) return;
        endedRef.current = true;
        done(typed);
    };
    return (
        <input
            ref={ref}
            className="bl-tree-input"
            aria-label={label}
            defaultValue={initial}
            spellCheck={false}
            onKeyDown={(e) => {
                if (e.key === "Enter") end(e.currentTarget.value);
                else if (e.key === "Escape") end(null);
            }}
            onBlur={(e) => end(e.currentTarget.value)}
        />
    );
}
