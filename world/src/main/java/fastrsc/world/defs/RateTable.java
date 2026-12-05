package fastrsc.world.defs;

import java.util.Arrays;

/** A success chance per level, from level 0: upstream's precomputed {@code double[]} rate tables. */
public final class RateTable {

    private final double[] rates;

    public RateTable(double[] rates) {
        this.rates = rates.clone();
    }

    public int size() {
        return rates.length;
    }

    public double rate(int level) {
        return rates[level];
    }

    public double[] toArray() {
        return rates.clone();
    }

    @Override
    public boolean equals(Object o) {
        return o instanceof RateTable t && Arrays.equals(rates, t.rates);
    }

    @Override
    public int hashCode() {
        return Arrays.hashCode(rates);
    }

    @Override
    public String toString() {
        return Arrays.toString(rates);
    }
}
