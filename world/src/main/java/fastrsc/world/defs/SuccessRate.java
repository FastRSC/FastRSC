package fastrsc.world.defs;

/** {@code external/SkillSuccessRate.java}: a level requirement and the low and high rates interpolated between. */
public record SuccessRate(int requiredLevel, int lowRate, int highRate) {}
