import {Component, type ReactNode} from "react";

/**
 * Keeps a view's failure to itself: a view that throws (a browser without WebGL 2, say) is left out, `onError` is
 * told, and the rest of the page stays up.
 */
export class ViewBoundary extends Component<{children: ReactNode; onError?: () => void}, {failed: boolean}> {
    override state = {failed: false};

    static getDerivedStateFromError(): {failed: boolean} {
        return {failed: true};
    }

    override componentDidCatch(error: unknown): void {
        console.error("[view]", error);
        this.props.onError?.();
    }

    override render(): ReactNode {
        return this.state.failed ? null : this.props.children;
    }
}
