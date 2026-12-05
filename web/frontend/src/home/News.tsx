import {NEWS, type NewsItem} from "./content";

/** News items, newest first: the day, the title, its line. */
export function NewsList({items}: {items: NewsItem[]}) {
    return (
        <ol className="news-list">
            {items.map((n) => (
                <li key={`${n.date}-${n.title}`}>
                    <time className="num" dateTime={n.date}>
                        {n.date}
                    </time>
                    <div>
                        <b>{n.title}</b>
                        {n.body && <p>{n.body}</p>}
                    </div>
                </li>
            ))}
        </ol>
    );
}

/** Every news item. */
export function News() {
    return (
        <main className="ac-page">
            <section className="card">
                <h1 className="card-title">News</h1>
                <NewsList items={NEWS} />
            </section>
        </main>
    );
}
