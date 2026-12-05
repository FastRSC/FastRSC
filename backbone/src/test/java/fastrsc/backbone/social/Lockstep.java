package fastrsc.backbone.social;

import java.util.List;

/**
 * Every world in lockstep: each step is every world's tick boundary, then every world's tick, then every world's
 * writes, then every world's reads. What a world sends in a tick applies everywhere at the next boundary, on every run.
 */
public final class Lockstep {

    /** A world as the lockstep host steps it. */
    public interface World {
        void boundary();

        void tick();

        void flush();

        void catchUp();
    }

    private final List<? extends World> worlds;

    public Lockstep(List<? extends World> worlds) {
        this.worlds = worlds;
    }

    public void step() {
        worlds.forEach(World::boundary);
        worlds.forEach(World::tick);
        worlds.forEach(World::flush);
        worlds.forEach(World::catchUp);
    }

    public void steps(int n) {
        for (int i = 0; i < n; i++) {
            step();
        }
    }
}
