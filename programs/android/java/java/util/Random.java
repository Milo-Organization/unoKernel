package java.util;

/** Gives the same numbers for the same seed as on every other device. */
public class Random implements java.io.Serializable {
    private static long others = 8682522807148012L;

    private long seed;
    private double nextOne;
    private boolean hasNextOne;

    public Random() {
        this(nextSeed() ^ System.nanoTime());
    }

    public Random(long seed) {
        setSeed(seed);
    }

    private static synchronized long nextSeed() {
        others *= 1181783497276652981L;
        return others;
    }

    public synchronized void setSeed(long seed) {
        this.seed = (seed ^ 0x5DEECE66DL) & (1L << 48) - 1;
        hasNextOne = false;
    }

    protected synchronized int next(int bits) {
        seed = seed * 0x5DEECE66DL + 0xBL & (1L << 48) - 1;
        return (int) (seed >>> 48 - bits);
    }

    public int nextInt() {
        return next(32);
    }

    public int nextInt(int end) {
        if (end <= 0) {
            throw new IllegalArgumentException("bound must be positive");
        }
        if ((end & -end) == end) {
            return (int) (end * (long) next(31) >> 31);
        }
        int bits;
        int value;
        do {
            bits = next(31);
            value = bits % end;
        } while (bits - value + (end - 1) < 0);
        return value;
    }

    public int nextInt(int start, int end) {
        return start + nextInt(end - start);
    }

    public long nextLong() {
        return ((long) next(32) << 32) + next(32);
    }

    public boolean nextBoolean() {
        return next(1) != 0;
    }

    public float nextFloat() {
        return next(24) / (float) (1 << 24);
    }

    public double nextDouble() {
        return (((long) next(26) << 27) + next(27)) / (double) (1L << 53);
    }

    public synchronized double nextGaussian() {
        if (hasNextOne) {
            hasNextOne = false;
            return nextOne;
        }
        double one;
        double two;
        double sum;
        do {
            one = 2 * nextDouble() - 1;
            two = 2 * nextDouble() - 1;
            sum = one * one + two * two;
        } while (sum >= 1 || sum == 0);
        double factor = Math.sqrt(-2 * Math.log(sum) / sum);
        nextOne = two * factor;
        hasNextOne = true;
        return one * factor;
    }

    public void nextBytes(byte[] bytes) {
        for (int i = 0; i < bytes.length;) {
            int value = nextInt();
            for (int n = Math.min(bytes.length - i, 4); n > 0; n--) {
                bytes[i++] = (byte) value;
                value >>= 8;
            }
        }
    }
}
