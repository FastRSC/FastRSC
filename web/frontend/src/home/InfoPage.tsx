import {useSite} from "./boot";
import {DISCLAIMER, PAGES, type InfoPart} from "./content";
import {anchorOf} from "./logic";
import {Sk} from "./Skeleton";

/** The footer every page ends with. */
export function Footer() {
    return (
        <footer className="hm-footer">
            <span>
                <Runs parts={DISCLAIMER} />
            </span>
        </footer>
    );
}

function Runs({parts}: {parts: InfoPart[]}) {
    return parts.map((p, i) =>
        typeof p === "string" ? (
            p
        ) : (
            <a key={i} href={p.href} target="_blank" rel="noopener noreferrer">
                {p.text}
            </a>
        ),
    );
}

/** One of the small pages (`content.ts` PAGES). */
export function InfoPageView({path}: {path: keyof typeof PAGES}) {
    const page = PAGES[path];
    const site = useSite();
    return (
        <main className="ac-page">
            <section className="card info">
                <h1 className="card-title">{page.title}</h1>
                {page.sections.map((s) => (
                    <div key={s.heading} id={anchorOf(s.heading)} className="info-sec">
                        <h2>{s.heading}</h2>
                        {s.lines.map((l, i) =>
                            typeof l === "object" && "list" in l ? (
                                <ul key={i} className="info-list">
                                    {l.list.map((item) => (
                                        <li key={item}>{item}</li>
                                    ))}
                                </ul>
                            ) : (
                                <p key={i}>
                                    {typeof l === "string" ? (
                                        l
                                    ) : Array.isArray(l) ? (
                                        <Runs parts={l} />
                                    ) : site ? (
                                        l(site)
                                    ) : (
                                        <Sk w="60%" />
                                    )}
                                </p>
                            ),
                        )}
                    </div>
                ))}
            </section>
        </main>
    );
}
