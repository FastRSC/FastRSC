import type {ReactNode} from "react";

/** A list or table with nothing in it: a dash, or what it says instead (`bad` for a failure). */
export function Empty({children = "—", bad = false}: {children?: ReactNode; bad?: boolean}) {
    return (
        <div className={bad ? "empty bad" : "empty"} role={bad ? "alert" : undefined}>
            {children}
        </div>
    );
}
