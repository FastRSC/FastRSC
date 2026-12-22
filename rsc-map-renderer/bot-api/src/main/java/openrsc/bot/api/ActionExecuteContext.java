package openrsc.bot.api;

import java.util.function.BinaryOperator;
import openrsc.bot.api.store.BotKey;
import openrsc.bot.api.store.GlobalKey;
import openrsc.bot.api.store.GlobalMapKey;
import org.jetbrains.annotations.NotNull;

/** What an {@link Action} executes against: the host's log, connection and stores for one bot. */
public interface ActionExecuteContext {

    /** Records a short phrase saying what the action is doing, for the host's log of the tick. */
    void describe(@NotNull String message);

    /**
     * Sends {@code packet} to the server; packets arrive in the order they are written. A packet whose
     * {@link Packet#requires()} the connected server lacks may be dropped instead.
     */
    void writePacket(@NotNull Packet packet);

    /** Saves {@code value} under {@code key} in the bot's persistent store. */
    <T> void store(@NotNull BotKey<T> key, @NotNull T value);

    <T> void storeDelete(@NotNull BotKey<T> key);

    /**
     * Folds {@code value} into the entry under {@code key} of the world-wide map {@code map}, as
     * {@link java.util.Map#merge} does, atomically against every other bot's fold of the same entry.
     */
    <K, V> void storeMerge(
            @NotNull GlobalMapKey<K, V> map, @NotNull K key, @NotNull V value, @NotNull BinaryOperator<V> remap);

    /**
     * Folds {@code value} into the world-wide value under {@code key}, as {@link java.util.Map#merge} does,
     * atomically against every other bot's fold of it.
     */
    <T> void storeMerge(@NotNull GlobalKey<T> key, @NotNull T value, @NotNull BinaryOperator<T> remap);

    /** Notes {@code value} under {@code key} for the current tick only; see {@link TickNotes}. */
    <T> void note(@NotNull TickKey<T> key, @NotNull T value);
}
