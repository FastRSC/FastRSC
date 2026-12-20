import {useState} from "react";
import {Icon} from "@rsc-map-renderer/world3d";
import {errorMessage} from "./errors";

/** One field of a {@link LoginForm}: the key its value is submitted under, its label and its input's kind. */
export interface LoginField {
    name: string;
    label: string;
    type?: "text" | "password";
    autoComplete?: string;
}

/** A name and a password, submitted as `username` and `password`. */
export const NAME_AND_PASSWORD: readonly LoginField[] = [
    {name: "username", label: "Name", type: "text", autoComplete: "username"},
    {name: "password", label: "Password", type: "password", autoComplete: "current-password"},
];

/**
 * A login form, in the overlay's look: `fields`, each one filled before it can be sent, and `submit`'s refusal shown
 * under them by its message. The first field has the focus as the form opens.
 */
export function LoginForm<T>({
    fields = NAME_AND_PASSWORD,
    submit,
    onLoggedIn,
    action = "Log in",
}: {
    fields?: readonly LoginField[];
    /** Logs in with the fields' values by their names; a refusal throws with what to tell the viewer. */
    submit: (values: Readonly<Record<string, string>>) => Promise<T>;
    onLoggedIn: (result: T) => void;
    /** The submit button's label. */
    action?: string;
}) {
    const [values, setValues] = useState<Readonly<Record<string, string>>>({});
    const [error, setError] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const filled = fields.every((f) => (values[f.name] ?? "") !== "");
    return (
        <form
            className="login-form"
            onSubmit={(e) => {
                e.preventDefault();
                setBusy(true);
                setError(null);
                submit(values)
                    .then(onLoggedIn, (err: unknown) => setError(errorMessage(err)))
                    .finally(() => setBusy(false));
            }}
        >
            {fields.map((f, i) => (
                <label key={f.name}>
                    <span className="section-label">{f.label}</span>
                    <span className="field">
                        <input
                            // The form opens for its first field.
                            autoFocus={i === 0}
                            type={f.type ?? "text"}
                            autoComplete={f.autoComplete}
                            value={values[f.name] ?? ""}
                            onChange={(e) => setValues((v) => ({...v, [f.name]: e.target.value}))}
                        />
                    </span>
                </label>
            ))}
            {/* Its line held from the first frame: a refusal coming back moves nothing. */}
            <div className="login-error" role="alert">
                {error && (
                    <>
                        <Icon name="alert" />
                        {error}
                    </>
                )}
            </div>
            <button type="submit" className="btn primary" disabled={busy || !filled}>
                {action}
            </button>
        </form>
    );
}
