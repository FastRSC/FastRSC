package org.teavm.classlib.jdk.jfr;

/** {@code jdk.jfr.Event} where there is no flight recorder: never enabled, so nothing is recorded. */
public abstract class TEvent {
    protected TEvent() {}

    public final boolean isEnabled() {
        return false;
    }

    public final boolean shouldCommit() {
        return false;
    }

    public final void begin() {}

    public final void end() {}

    public final void commit() {}
}
