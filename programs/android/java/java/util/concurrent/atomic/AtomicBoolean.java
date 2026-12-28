package java.util.concurrent.atomic;

public class AtomicBoolean implements java.io.Serializable {
    private volatile boolean value;

    public AtomicBoolean() {
    }

    public AtomicBoolean(boolean value) {
        this.value = value;
    }

    public final boolean get() {
        return value;
    }

    public final synchronized void set(boolean value) {
        this.value = value;
    }

    public final void lazySet(boolean value) {
        set(value);
    }

    public final synchronized boolean getAndSet(boolean value) {
        boolean old = this.value;
        this.value = value;
        return old;
    }

    public final synchronized boolean compareAndSet(boolean old, boolean value) {
        if (this.value != old) {
            return false;
        }
        this.value = value;
        return true;
    }

    @Override
    public String toString() {
        return String.valueOf(value);
    }
}
