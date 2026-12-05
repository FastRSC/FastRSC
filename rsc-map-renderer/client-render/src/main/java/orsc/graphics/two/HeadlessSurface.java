package orsc.graphics.two;

import orsc.Config;

/**
 * A {@link GraphicsController} drawn into memory. The scene's sprites go to the painter given to {@link
 * #setEntityPainter}; without one, to the base class's sprite table, as the client's own.
 */
public final class HeadlessSurface extends GraphicsController {

    /** Paints a scene sprite: the arguments of {@link GraphicsController#drawEntity}. */
    @FunctionalInterface
    public interface EntityPainter {
        void drawEntity(
                HeadlessSurface surface, int id, int x, int y, int width, int height, int overlayMovement, int skew);
    }

    private EntityPainter painter;

    public HeadlessSurface(Config config, int width, int height, int spriteCount) {
        super(config, width, height, spriteCount);
    }

    public void setEntityPainter(EntityPainter painter) {
        this.painter = painter;
    }

    @Override
    public void drawEntity(int index, int x, int y, int width, int height, int var1, int var8) {
        if (painter != null) {
            painter.drawEntity(this, index, x, y, width, height, var1, var8);
        } else {
            super.drawEntity(index, x, y, width, height, var1, var8);
        }
    }
}
