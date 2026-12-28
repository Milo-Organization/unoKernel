package java.util;

public class BitSet implements Cloneable, java.io.Serializable {
    private long[] words;

    public BitSet() {
        this(64);
    }

    public BitSet(int bits) {
        words = new long[bits + 63 >> 6];
    }

    public void set(int bit) {
        if (bit >> 6 >= words.length) {
            words = Arrays.copyOf(words, Math.max(words.length * 2, (bit >> 6) + 1));
        }
        words[bit >> 6] |= 1L << bit;
    }

    public void set(int bit, boolean value) {
        if (value) {
            set(bit);
        } else {
            clear(bit);
        }
    }

    public void set(int start, int end) {
        for (int i = start; i < end; i++) {
            set(i);
        }
    }

    public void clear(int bit) {
        if (bit >> 6 < words.length) {
            words[bit >> 6] &= ~(1L << bit);
        }
    }

    public void clear() {
        Arrays.fill(words, 0);
    }

    public void flip(int bit) {
        set(bit, !get(bit));
    }

    public boolean get(int bit) {
        return bit >> 6 < words.length && (words[bit >> 6] >> bit & 1) != 0;
    }

    public int nextSetBit(int start) {
        for (int i = start; i < words.length * 64; i++) {
            if (get(i)) {
                return i;
            }
        }
        return -1;
    }

    public int nextClearBit(int start) {
        int bit = start;
        while (get(bit)) {
            bit++;
        }
        return bit;
    }

    public int cardinality() {
        int count = 0;
        for (long word : words) {
            count += Long.bitCount(word);
        }
        return count;
    }

    public int length() {
        for (int i = words.length * 64 - 1; i >= 0; i--) {
            if (get(i)) {
                return i + 1;
            }
        }
        return 0;
    }

    public int size() {
        return words.length * 64;
    }

    public boolean isEmpty() {
        return length() == 0;
    }

    public void and(BitSet other) {
        for (int i = 0; i < words.length; i++) {
            words[i] &= i < other.words.length ? other.words[i] : 0;
        }
    }

    public void or(BitSet other) {
        words = Arrays.copyOf(words, Math.max(words.length, other.words.length));
        for (int i = 0; i < other.words.length; i++) {
            words[i] |= other.words[i];
        }
    }

    @Override
    public Object clone() {
        BitSet other = new BitSet();
        other.words = words.clone();
        return other;
    }
}
