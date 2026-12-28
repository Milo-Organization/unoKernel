package java.lang;

import java.util.HashMap;
import java.util.function.Supplier;

public class ThreadLocal<T> {
    /** All values of one thread. */
    static final class Values extends HashMap<ThreadLocal<?>, Object> {
    }

    public ThreadLocal() {
    }

    public static <S> ThreadLocal<S> withInitial(Supplier<? extends S> make) {
        return new ThreadLocal<S>() {
            @Override
            protected S initialValue() {
                return make.get();
            }
        };
    }

    protected T initialValue() {
        return null;
    }

    private static Values values() {
        Thread thread = Thread.currentThread();
        if (thread.values == null) {
            thread.values = new Values();
        }
        return thread.values;
    }

    public T get() {
        Values values = values();
        if (!values.containsKey(this)) {
            values.put(this, initialValue());
        }
        return (T) values.get(this);
    }

    public void set(T value) {
        values().put(this, value);
    }

    public void remove() {
        values().remove(this);
    }
}
