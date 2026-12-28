package java.util.concurrent.atomic;

public class AtomicLongArray implements java.io.Serializable {
    private final long[] items;

    public AtomicLongArray(int length) {
        items = new long[length];
    }

    public final int length() {
        return items.length;
    }

    public final synchronized long get(int index) {
        return items[index];
    }

    public final synchronized void set(int index, long value) {
        items[index] = value;
    }

    public final synchronized long addAndGet(int index, long more) {
        items[index] += more;
        return items[index];
    }

    public final long incrementAndGet(int index) {
        return addAndGet(index, 1);
    }

    public final synchronized boolean compareAndSet(int index, long old, long value) {
        if (items[index] != old) {
            return false;
        }
        items[index] = value;
        return true;
    }
}
