package java.util.concurrent.atomic;

import java.util.function.LongBinaryOperator;
import java.util.function.LongUnaryOperator;

public class AtomicLong extends Number {
    private volatile long value;

    public AtomicLong() {
    }

    public AtomicLong(long value) {
        this.value = value;
    }

    public final long get() {
        return value;
    }

    public final synchronized void set(long value) {
        this.value = value;
    }

    public final void lazySet(long value) {
        set(value);
    }

    public final synchronized long getAndSet(long value) {
        long old = this.value;
        this.value = value;
        return old;
    }

    public final synchronized boolean compareAndSet(long old, long value) {
        if (this.value != old) {
            return false;
        }
        this.value = value;
        return true;
    }

    public final synchronized long addAndGet(long more) {
        value += more;
        return value;
    }

    public final synchronized long getAndAdd(long more) {
        long old = value;
        value += more;
        return old;
    }

    public final long incrementAndGet() {
        return addAndGet(1);
    }

    public final long decrementAndGet() {
        return addAndGet(-1);
    }

    public final long getAndIncrement() {
        return getAndAdd(1);
    }

    public final long getAndDecrement() {
        return getAndAdd(-1);
    }

    public final synchronized long updateAndGet(LongUnaryOperator change) {
        value = change.applyAsLong(value);
        return value;
    }

    public final synchronized long getAndUpdate(LongUnaryOperator change) {
        long old = value;
        value = change.applyAsLong(value);
        return old;
    }

    public final synchronized long accumulateAndGet(long other, LongBinaryOperator join) {
        value = join.applyAsLong(value, other);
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
