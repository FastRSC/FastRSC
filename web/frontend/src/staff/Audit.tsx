import {useState} from "react";
import {navigate} from "../home/router";
import {PhoneSort} from "../home/SortHead";
import {fetchActions, type AuditFilter} from "./api";
import {ActionRows, actionPage, Failed, firstToCome, More, usePages} from "./common";
import {ACTION_COLUMNS, ACTIONS_FIRST, auditHref, dayMs, readAudit, readSort} from "./logic";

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
 * The staff rows (`staff_actions`), newest first until a heading sorts them (`?sort=`, `?desc=`), by issuer, account,
 * action and UTC days; below `audit_all` the viewer's own rows alone, and no issuer to choose.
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
                action: applied.action,
                fromMs: dayMs(applied.from),
                toMs: dayMs(applied.to, true),
                sort,
                cursor,
            }).then(actionPage),
        search,
    );
    const set = (k: keyof AuditFilter) => (v: string) => setTyped((f) => ({...f, [k]: v}));
    return (
        <section className="card st-card">
            <form
                className="st-filters"
                onSubmit={(e) => {
                    e.preventDefault();
                    navigate(auditHref(typed, sort), true);
                }}
            >
                {everyone && <Field label="By" value={typed.issuer} onChange={set("issuer")} />}
                <Field label="Account" value={typed.account} onChange={set("account")} />
                <Field label="Action" value={typed.action} onChange={set("action")} />
                <Field label="From" type="date" value={typed.from} onChange={set("from")} />
                <Field label="To" type="date" value={typed.to} onChange={set("to")} />
                <button type="submit" className="btn primary">
                    Filter
                </button>
                <PhoneSort columns={ACTION_COLUMNS} sort={sort} onSort={sortTo} />
            </form>
            {pages.error != null && <Failed error={pages.error} />}
            <ActionRows rows={pages.rows} sort={sort} onSort={sortTo} toCome={firstToCome(pages)} />
            <More count={pages.rows.length} done={pages.done} loading={pages.loading} more={pages.more} />
        </section>
    );
}
