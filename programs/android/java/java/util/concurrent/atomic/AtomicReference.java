package java.util.concurrent.atomic;

import java.util.function.BinaryOperator;
import java.util.function.UnaryOperator;

public class AtomicReference<V> implements java.io.Serializable {
    private volatile V value;

    public AtomicReference() {
    }

    public AtomicReference(V value) {
        this.value = value;
    }

    public final V get() {
        return value;
    }

    public final synchronized void set(V value) {
        this.value = value;
    }

    public final void lazySet(V value) {
        set(value);
    }

    public final synchronized V getAndSet(V value) {
        V old = this.value;
        this.value = value;
        return old;
    }

    public final synchronized boolean compareAndSet(V old, V value) {
        if (this.value != old) {
            return false;
        }
        this.value = value;
        return true;
    }

    public final synchronized V updateAndGet(UnaryOperator<V> change) {
        value = change.apply(value);
        return value;
    }

    public final synchronized V getAndUpdate(UnaryOperator<V> change) {
        V old = value;
        value = change.apply(value);
        return old;
    }

    public final synchronized V accumulateAndGet(V other, BinaryOperator<V> join) {
        value = join.apply(value, other);
        return value;
    }

    @Override
    public String toString() {
        return String.valueOf(value);
    }
}
