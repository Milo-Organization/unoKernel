package java.util.stream;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.Iterator;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Optional;
import java.util.function.BinaryOperator;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.IntFunction;
import java.util.function.Predicate;
import java.util.function.Supplier;
import java.util.function.ToDoubleFunction;
import java.util.function.ToIntFunction;
import java.util.function.ToLongFunction;
import java.util.function.UnaryOperator;

/** Items that go through several steps. Every step here works on all of them at once. */
public interface Stream<T> extends BaseStream<T, Stream<T>> {
    /** The items, in a list that nobody else has. */
    List<T> items();

    static <T> Stream<T> from(List<T> items) {
        return new Stream<T>() {
            @Override
            public List<T> items() {
                return items;
            }
        };
    }

    static <T> Stream<T> empty() {
        return from(new ArrayList<>());
    }

    static <T> Stream<T> of(T item) {
        return from(new ArrayList<>(Collections.singletonList(item)));
    }

    static <T> Stream<T> of(T... items) {
        return from(new ArrayList<>(Arrays.asList(items)));
    }

    static <T> Stream<T> concat(Stream<? extends T> one, Stream<? extends T> two) {
        List<T> all = new ArrayList<>(one.items());
        all.addAll(two.items());
        return from(all);
    }

    static <T> Stream<T> generate(Supplier<? extends T> make) {
        return new Endless<>(count -> {
            List<T> items = new ArrayList<>();
            while (items.size() < count) {
                items.add(make.get());
            }
            return items;
        });
    }

    static <T> Stream<T> iterate(T first, UnaryOperator<T> next) {
        return new Endless<>(count -> {
            List<T> items = new ArrayList<>();
            T item = first;
            for (int i = 0; i < count; i++) {
                items.add(item);
                item = next.apply(item);
            }
            return items;
        });
    }

    /** Only `limit` makes sense for these. */
    class Endless<T> implements Stream<T> {
        private final IntFunction<List<T>> make;

        Endless(IntFunction<List<T>> make) {
            this.make = make;
        }

        @Override
        public List<T> items() {
            throw new UnsupportedOperationException("the stream has no end");
        }

        @Override
        public Stream<T> limit(long count) {
            return from(make.apply((int) count));
        }
    }

    @Override
    default Iterator<T> iterator() {
        return items().iterator();
    }

    default Stream<T> filter(Predicate<? super T> test) {
        List<T> left = new ArrayList<>();
        for (T item : items()) {
            if (test.test(item)) {
                left.add(item);
            }
        }
        return from(left);
    }

    default <R> Stream<R> map(Function<? super T, ? extends R> change) {
        List<R> changed = new ArrayList<>();
        for (T item : items()) {
            changed.add(change.apply(item));
        }
        return from(changed);
    }

    default <R> Stream<R> flatMap(Function<? super T, ? extends Stream<? extends R>> change) {
        List<R> all = new ArrayList<>();
        for (T item : items()) {
            all.addAll(change.apply(item).items());
        }
        return from(all);
    }

    default IntStream mapToInt(ToIntFunction<? super T> change) {
        List<T> items = items();
        int[] numbers = new int[items.size()];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = change.applyAsInt(items.get(i));
        }
        return IntStream.of(numbers);
    }

    default LongStream mapToLong(ToLongFunction<? super T> change) {
        List<T> items = items();
        long[] numbers = new long[items.size()];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = change.applyAsLong(items.get(i));
        }
        return LongStream.of(numbers);
    }

    default DoubleStream mapToDouble(ToDoubleFunction<? super T> change) {
        List<T> items = items();
        double[] numbers = new double[items.size()];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = change.applyAsDouble(items.get(i));
        }
        return DoubleStream.of(numbers);
    }

    default Stream<T> distinct() {
        return from(new ArrayList<>(new LinkedHashSet<>(items())));
    }

    default Stream<T> sorted() {
        return sorted(null);
    }

    default Stream<T> sorted(Comparator<? super T> order) {
        List<T> sorted = new ArrayList<>(items());
        sorted.sort(order);
        return from(sorted);
    }

    default Stream<T> peek(Consumer<? super T> action) {
        items().forEach(action);
        return this;
    }

    default Stream<T> limit(long count) {
        List<T> items = items();
        return from(new ArrayList<>(items.subList(0, (int) Math.min(count, items.size()))));
    }

    default Stream<T> skip(long count) {
        List<T> items = items();
        return from(new ArrayList<>(items.subList((int) Math.min(count, items.size()), items.size())));
    }

    default void forEach(Consumer<? super T> action) {
        items().forEach(action);
    }

    default void forEachOrdered(Consumer<? super T> action) {
        items().forEach(action);
    }

    default Object[] toArray() {
        return items().toArray();
    }

    default <A> A[] toArray(IntFunction<A[]> make) {
        return items().toArray(make.apply(items().size()));
    }

    default List<T> toList() {
        return Collections.unmodifiableList(items());
    }

    default <R, A> R collect(Collector<? super T, A, R> collector) {
        return ((Collector<T, A, R>) collector).make.apply(items());
    }

    default T reduce(T start, BinaryOperator<T> join) {
        T result = start;
        for (T item : items()) {
            result = join.apply(result, item);
        }
        return result;
    }

    default Optional<T> reduce(BinaryOperator<T> join) {
        T result = null;
        for (T item : items()) {
            result = result == null ? item : join.apply(result, item);
        }
        return Optional.ofNullable(result);
    }

    default Optional<T> min(Comparator<? super T> order) {
        return items().isEmpty() ? Optional.empty() : Optional.of(Collections.min(items(), order));
    }

    default Optional<T> max(Comparator<? super T> order) {
        return items().isEmpty() ? Optional.empty() : Optional.of(Collections.max(items(), order));
    }

    default long count() {
        return items().size();
    }

    default boolean anyMatch(Predicate<? super T> test) {
        for (T item : items()) {
            if (test.test(item)) {
                return true;
            }
        }
        return false;
    }

    default boolean allMatch(Predicate<? super T> test) {
        return !anyMatch(item -> !test.test(item));
    }

    default boolean noneMatch(Predicate<? super T> test) {
        return !anyMatch(test);
    }

    default Optional<T> findFirst() {
        return items().isEmpty() ? Optional.empty() : Optional.of(items().get(0));
    }

    default Optional<T> findAny() {
        return findFirst();
    }
}
