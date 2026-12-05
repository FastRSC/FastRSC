package fastrsc.content.api.model.world.region;

/** Upstream's {@code TileValue} (com/openrsc/server/model/world/region/TileValue.java), as ported content reaches it: a stub throws until it is built. */
public class TileValue {

    /** TileValue.java:6: {@code CollisionFlag.FULL_BLOCK} (CollisionFlag.java:18). */
    public byte traversalMask = 0x70;

    public short diagWallVal;

    public byte horizontalWallVal;

    public byte overlay;

    public byte verticalWallVal;

    public boolean projectileAllowed;

    public boolean originalProjectileAllowed;
}
