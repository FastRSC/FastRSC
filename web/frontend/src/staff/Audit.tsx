import {useState} from "react";
import {Menu} from "@base-ui/react/menu";
import {Icon} from "@rsc-map-renderer/world3d/ui/icons.tsx";
import {navigate} from "../home/router";
import {PhoneSort} from "../home/SortHead";
import {useOnce} from "../home/useData";
import {fetchActionKinds, fetchActions, type ActionKind, type AuditFilter} from "./api";
import {ActionRows, actionPage, Failed, firstToCome, More, usePages} from "./common";
import {ACTION_COLUMNS, ACTIONS_FIRST, auditHref, dayMs, readAudit, readSort} from "./logic";
import {Empty} from "../ui/Empty";

/** A filter's field: its label over its input. */
function Field({
    label,
    value,
    type = "text",
    onChange,
}: {
    label: string;
    value: string;
    type?: "text" | "date";
    onChange: (v: string) => void;
}) {
    return (
        <label className="st-filter">
            <span className="section-label">{label}</span>
            <span className="field">
                <input
                    type={type}
                    value={value}
                    maxLength={64}
                    spellCheck={false}
                    autoComplete="off"
                    onChange={(e) => onChange(e.target.value)}
                />
            </span>
        </label>
    );
}

/**
 * The actions filtered by: a button saying which are checked, opening a menu of every action the audit holds (`kinds`,
 * null while to come) by label to check, `onChange` given the checked ones in the menu's order; and first, while none
 * is checked, the toggle that adds the routine rows (views and website sessions), which the audit leaves out until
 * then. A checked action the audit does not hold stays in the menu, to be unchecked.
 */
function ActionPicker({
    kinds,
    checked,
    routine,
    onChange,
    onRoutine,
}: {
    kinds: readonly ActionKind[] | null;
    checked: readonly string[];
    routine: boolean;
    onChange: (next: string[]) => void;
    onRoutine: (on: boolean) => void;
}) {
    const known = kinds ?? [];
    const offered = [
        ...known,
        ...checked
            .filter((a) => !known.some((k) => k.action === a))
            .map((a) => ({action: a, label: a, routine: false})),
    ];
    const n = checked.length;
    const toggle = (a: string, on: boolean) => {
        const next = new Set(checked);
        if (on) next.add(a);
        else next.delete(a);
        onChange(offered.map((k) => k.action).filter((x) => next.has(x)));
    };
    const one = n === 1 ? (offered.find((k) => k.action === checked[0])?.label ?? checked[0]) : null;
    return (
        <Menu.Root modal={false}>
            <Menu.Trigger className={"btn st-actions-btn" + (n > 0 || routine ? " on" : "")}>
                {n === 0 ? (routine ? "Every action" : "Action") : (one ?? `${n} actions`)}
                <Icon name="chev" size={14} />
            </Menu.Trigger>
            <Menu.Portal className="ov">
                <Menu.Positioner className="st-actions-at" align="start" sideOffset={4}>
                    <Menu.Popup className="panel surface st-actions-menu">
                        <Menu.CheckboxItem
                            className={(s) => "list-row" + (s.highlighted ? " cursor" : "") + (n > 0 ? " muted" : "")}
                            checked={routine}
                            disabled={n > 0}
                            onCheckedChange={onRoutine}
                        >
                            <span className="tick">{routine && <Icon name="check" size={14} />}</span>
                            <span className="grow">Views and sign-ins</span>
                        </Menu.CheckboxItem>
                        <div className="st-actions-sep" role="separator" />
                        {offered.map((k) => (
                            <Menu.CheckboxItem
                                key={k.action}
                                className={(s) => "list-row" + (s.highlighted ? " cursor" : "")}
                                checked={checked.includes(k.action)}
                                onCheckedChange={(on) => toggle(k.action, on)}
                            >
                                <span className="tick">
                                    {checked.includes(k.action) && <Icon name="check" size={14} />}
                                </span>
                                <span className="grow">{k.label}</span>
                            </Menu.CheckboxItem>
                        ))}
                        {offered.length === 0 && <Empty />}
                    </Menu.Popup>
                </Menu.Positioner>
            </Menu.Portal>
        </Menu.Root>
    );
}

/**
 * The staff rows (`staff_actions`), newest first until a heading sorts them (`?sort=`, `?desc=`), by issuer, account,
 * actions (`?action=` each, applied as they are checked; with none, the real actions, and the views and sign-ins too
 * with `?routine=1`) and UTC days; below `audit_all` the viewer's own rows alone, and no issuer to choose.
 */
export function Audit({search, capabilities}: {search: string; capabilities: readonly string[]}) {
    const applied = readAudit(search);
    const sort = readSort(search, ACTION_COLUMNS, ACTIONS_FIRST);
    const sortTo = (next: typeof sort) => navigate(auditHref(applied, next), true);
    const everyone = capabilities.includes("audit_all");
    const [typed, setTyped] = useState<AuditFilter>(applied);
    const pages = usePages(
        (cursor) =>
            fetchActions({
                issuer: everyone ? applied.issuer : "",
                account: applied.account,
                actions: applied.actions,
                routine: applied.routine,
                fromMs: dayMs(applied.from),
                toMs: dayMs(applied.to, true),
                sort,
                cursor,
            }).then(actionPage),
        search,
    );
    const kinds = useOnce(fetchActionKinds, "action-kinds");
    const set = (k: Exclude<keyof AuditFilter, "actions" | "routine">) => (v: string) =>
        setTyped((f) => ({...f, [k]: v}));
    return (
        <section className="card st-card">
            <form
                className="st-filters"
                onSubmit={(e) => {
                    e.preventDefault();
                    navigate(auditHref({...typed, actions: applied.actions, routine: applied.routine}, sort), true);
                }}
            >
                {everyone && <Field label="By" value={typed.issuer} onChange={set("issuer")} />}
                <Field label="Account" value={typed.account} onChange={set("account")} />
                <Field label="From" type="date" value={typed.from} onChange={set("from")} />
                <Field label="To" type="date" value={typed.to} onChange={set("to")} />
                <ActionPicker
                    kinds={kinds.data}
                    checked={applied.actions}
                    routine={applied.routine}
                    onChange={(next) =>
                        navigate(auditHref({...typed, actions: next, routine: applied.routine}, sort), true)
                    }
                    onRoutine={(on) =>
                        navigate(auditHref({...typed, actions: applied.actions, routine: on}, sort), true)
                    }
                />
                <button type="submit" className="btn primary">
                    Filter
                </button>
                <PhoneSort columns={ACTION_COLUMNS} sort={sort} onSort={sortTo} />
            </form>
            {pages.error != null && <Failed error={pages.error} />}
            {kinds.error != null && <Failed error={kinds.error} />}
            <ActionRows rows={pages.rows} sort={sort} onSort={sortTo} toCome={firstToCome(pages)} />
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </section>
    );
}
