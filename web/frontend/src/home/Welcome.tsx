import type {Me} from "./api";
import {NewAccount} from "./Characters";
import {WELCOME} from "./content";
import {afterWelcome} from "./logic";
import {navigate} from "./router";

/**
 * The first-character step: a user who owns no account makes one here, the characters page's own name field with its
 * live check, lit and focused, before the rest of their pages open; then to the page asked for (`back`), else the characters page, the
 * new one highlighted.
 */
export function Welcome({me, back, onMade}: {me: Me; back: string | null; onMade: () => void}) {
    return (
        <main className="ac-page wc-page">
            <section className="card wc-card">
                <h1 className="card-title">{WELCOME}</h1>
                <NewAccount
                    me={me}
                    first
                    onMade={(name) => {
                        onMade();
                        navigate(afterWelcome(back, name));
                    }}
                />
            </section>
        </main>
    );
}
