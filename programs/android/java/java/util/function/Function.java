package java.util.function;

@FunctionalInterface
public interface Function<T, R> {
    R apply(T value);

    default <V> Function<T, V> andThen(Function<? super R, ? extends V> next) {
        return value -> next.apply(apply(value));
    }

    default <V> Function<V, R> compose(Function<? super V, ? extends T> first) {
        return value -> apply(first.apply(value));
    }

    static <T> Function<T, T> identity() {
        return value -> value;
    }
}
