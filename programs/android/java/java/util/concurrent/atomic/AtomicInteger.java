package java.util.concurrent.atomic;

import java.util.function.IntBinaryOperator;
import java.util.function.IntUnaryOperator;

public class AtomicInteger extends Number {
    private volatile int value;

    public AtomicInteger() {
    }

    public AtomicInteger(int value) {
        this.value = value;
    }

    public final int get() {
        return value;
    }

    public final synchronized void set(int value) {
        this.value = value;
    }

    public final void lazySet(int value) {
        set(value);
    }

    public final synchronized int getAndSet(int value) {
        int old = this.value;
        this.value = value;
        return old;
    }

    public final synchronized boolean compareAndSet(int old, int value) {
        if (this.value != old) {
            return false;
        }
        this.value = value;
        return true;
    }

    public final synchronized int addAndGet(int more) {
        value += more;
        return value;
    }

    public final synchronized int getAndAdd(int more) {
        int old = value;
        value += more;
        return old;
    }

    public final int incrementAndGet() {
        return addAndGet(1);
    }

    public final int decrementAndGet() {
        return addAndGet(-1);
    }

    public final int getAndIncrement() {
        return getAndAdd(1);
    }

    public final int getAndDecrement() {
        return getAndAdd(-1);
    }

    public final synchronized int updateAndGet(IntUnaryOperator change) {
        value = change.applyAsInt(value);
        return value;
    }

    public final synchronized int getAndUpdate(IntUnaryOperator change) {
        int old = value;
        value = change.applyAsInt(value);
        return old;
    }

    public final synchronized int accumulateAndGet(int other, IntBinaryOperator join) {
        value = join.applyAsInt(value, other);
        return value;
    }

    @Override
    public int intValue() {
        return (int) value;
    }

    @Override
    public long longValue() {
        return value;
    }

    @Override
    public float floatValue() {
        return value;
    }

    @Override
    public double doubleValue() {
        return value;
    }

    @Override
    public String toString() {
        return String.valueOf(value);
    }
}
