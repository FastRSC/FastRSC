package openrsc.bot.api;

import java.util.List;
import openrsc.gamedata.geometry.Point;
import org.jetbrains.annotations.Nullable;

/**
 * A player as one tick left him. His trail is held as {@code trailCode} and {@code trailEnd}, read through
 * {@link #trail()}.
 */
public record FrozenPlayer(
        int serverIndex,
        @Nullable String username,
        int x,
        int z,
        int sprite,
        Appearance appearance,
        int currentHits,
        int maxHits,
        int lastDamage,
        long lastDamageTick,
        @Nullable String lastChat,
        long lastChatTick,
        int actionBubbleItemId,
        long actionBubbleTick,
        long retreatTick,
        int stepDir,
        long trailCode,
        int trailEnd)
        implements Player {

    @Override
    public List<Point> trail() {
        return PlayerTrail.list(trailCode, trailEnd, point());
    }

    @Override
    public int combatLevel() {
        return appearance.combatLevel();
    }

    @Override
    public boolean skulled() {
        return appearance.skulled();
    }

    @Override
    public @Nullable String appearanceToken() {
        return appearance.token();
    }

    @Override
    public String toString() {
        return "Player{idx=" + serverIndex + (username != null ? " " + username : "") + " @(" + x + "," + z + ") spr="
                + sprite + "}";
    }
}
