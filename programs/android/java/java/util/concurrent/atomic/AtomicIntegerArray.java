package java.util.concurrent.atomic;

public class AtomicIntegerArray implements java.io.Serializable {
    private final int[] items;

    public AtomicIntegerArray(int length) {
        items = new int[length];
    }

    public final int length() {
        return items.length;
    }

    public final synchronized int get(int index) {
        return items[index];
    }

    public final synchronized void set(int index, int value) {
        items[index] = value;
    }

    public final synchronized int addAndGet(int index, int more) {
        items[index] += more;
        return items[index];
    }

    public final int incrementAndGet(int index) {
        return addAndGet(index, 1);
    }

    public final synchronized boolean compareAndSet(int index, int old, int value) {
        if (items[index] != old) {
            return false;
        }
        items[index] = value;
        return true;
    }
}
