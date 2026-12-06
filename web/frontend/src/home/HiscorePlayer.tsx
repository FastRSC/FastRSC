import {Icon} from "@world3d/ui/icons";
import {ApiError, fetchHiscoreCharacter, type HiscoreStanding, type HiscoreTable, type Realm} from "./api";
import {useSite} from "./boot";
import {hiscoresHref, playerHref, TableIcon} from "./Hiscores";
import {hiscoreTables, IRON_MODES} from "./logic";
import {num} from "./numbers";
import {RealmSwitch} from "./RealmSwitch";
import {follow} from "./router";
import {nameWidth, Sk, skRows} from "./Skeleton";
import {useOnce} from "./useData";

/**
 * A character on a realm's hiscores, as rsc.vet's player page shows one: its name, its iron man mode's tag, and for
 * Overall and each skill's table, the realm's hiscores tables in their order, its rank, level and experience. Each
 * table's name leads to that table narrowed to the character's name. A character the hiscores do not list has no page:
 * "No such character.", as for a name of none.
 */
export function HiscorePlayer({realms, realm, name}: {realms: Realm[]; realm: string; name: string}) {
    const known = realms.some((r) => r.key === realm);
    const data = useOnce(() => fetchHiscoreCharacter(realm, name), known ? `${realm}|${name}` : null);
    const site = useSite();
    const c = data.data;
    const tables = hiscoreTables(site?.realms.find((r) => r.realm === realm)?.skills ?? c?.skills.length ?? 18);
    const missing = !known || (data.error instanceof ApiError && data.error.status === 404);
    const standing = (table: string): HiscoreStanding | null => {
        if (c == null) return null;
        if (table === "overall") return c.overall;
        const skill = /^skill:(\d+)$/.exec(table);
        return skill ? (c.skills[Number(skill[1])] ?? null) : null;
    };
    return (
        <main className="hs-page hp-page">
            <div className="page-head hs-head">
                <a
                    className="btn ghost icon"
                    href={hiscoresHref(realm, {table: "overall", mode: 0, page: 1, name: null})}
                    onClick={follow}
                    aria-label="Hiscores"
                >
                    <Icon name="back" />
                </a>
                {realms.length > 1 && (
                    <RealmSwitch realms={realms} shown={realm} href={(r) => playerHref(r, c?.account ?? name)} />
                )}
                <h1>
                    {c?.account ?? (missing ? name : <Sk w={nameWidth(2)} />)}
                    {c != null && c.iron > 0 && <span className="hs-iron">{IRON_MODES[c.iron]?.tag ?? ""}</span>}
                </h1>
            </div>
            {missing ? (
                <section className="card pl-card">
                    <p className="muted">{known ? "No such character." : "No such realm."}</p>
                </section>
            ) : (
                <section className="card hp-table" aria-busy={c == null || undefined}>
                    <div className="hs-thead hp-row">
                        <span>Skill</span>
                        <span className="r">Rank</span>
                        <span className="r">Level</span>
                        <span className="r">XP</span>
                    </div>
                    {tables.map((t, i) => {
                        const st = standing(t.key);
                        return (
                            <div key={t.key} className="hs-row hp-row">
                                <a
                                    className="hp-skill"
                                    href={hiscoresHref(realm, {
                                        table: t.key as HiscoreTable,
                                        mode: 0,
                                        page: 1,
                                        name: c?.account ?? name,
                                    })}
                                    onClick={follow}
                                >
                                    <span className="hs-ico">
                                        <TableIcon choice={t} box={18} />
                                    </span>
                                    {t.label}
                                </a>
                                {st == null ? (
                                    skRows(3).map((k) => (
                                        <span key={k} className="r">
                                            <Sk w={k === 2 ? 72 : 22 + (i % 3) * 6} />
                                        </span>
                                    ))
                                ) : (
                                    <>
                                        <span className="num r muted">{st.rank == null ? "—" : num(st.rank)}</span>
                                        <span className="num r">{num(st.level)}</span>
                                        <span className="num r">{num(st.value)}</span>
                                    </>
                                )}
                            </div>
                        );
                    })}
                </section>
            )}
        </main>
    );
}
