package java.lang.ref;

public abstract class Reference<T> {
    public abstract T get();

    public abstract void clear();

    public boolean enqueue() {
        return false;
    }

    public boolean isEnqueued() {
        return false;
    }
}
