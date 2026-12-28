package java.util.function;

@FunctionalInterface
public interface BiFunction<T, U, R> {
    R apply(T one, U two);
}
