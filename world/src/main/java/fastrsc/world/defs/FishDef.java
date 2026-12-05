package fastrsc.world.defs;

/**
 * One catch at a fishing spot, {@code external/ObjectFishDef.java}.
 *
 * @param bounds {@code lowRate}, {@code highRate} and {@code requiredLevel} again, as
 *     {@code ObjectFishingDef.calculateFishRates} copies them ({@code ObjectFishingDef.java:86})
 * @param rate the chance per level that {@code calculateFishRates} computes
 */
public record FishDef(int exp, int fishId, int requiredLevel, int lowRate, int highRate, SuccessRate bounds, RateTable rate) {}
