import {flashAt} from "./Tooltip";

/** Copies `text` and, once it is on the clipboard, confirms it at `at`; says where copying is refused. */
export function copyWithFlash(text: string, at: Element): void {
    // Typed as always present; it is absent outside a secure context.
    const clipboard = navigator.clipboard as Clipboard | undefined;
    if (!clipboard) {
        flashAt(at, "Can't copy here");
        return;
    }
    clipboard.writeText(text).then(
        () => flashAt(at),
        () => flashAt(at, "Copy refused"),
    );
}
