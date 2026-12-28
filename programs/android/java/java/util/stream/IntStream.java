package java.util.stream;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.OptionalInt;
import java.util.OptionalDouble;
import java.util.function.IntBinaryOperator;
import java.util.function.IntConsumer;
import java.util.function.IntFunction;
import java.util.function.IntPredicate;
import java.util.function.IntUnaryOperator;

/** Numbers that go through several steps. */
public final class IntStream {
    private final int[] items;

    private IntStream(int[] items) {
        this.items = items;
    }

    public static IntStream of(int... items) {
        return new IntStream(items.clone());
    }

    public static IntStream empty() {
        return new IntStream(new int[0]);
    }

    public static IntStream range(int start, int end) {
        int[] items = new int[(int) Math.max(end - start, 0)];
        for (int i = 0; i < items.length; i++) {
            items[i] = start + i;
        }
        return new IntStream(items);
    }

    public static IntStream rangeClosed(int start, int end) {
        return range(start, end + 1);
    }

    public LongStream asLongStream() {
        long[] all = new long[items.length];
        for (int i = 0; i < all.length; i++) {
            all[i] = items[i];
        }
        return LongStream.of(all);
    }

    public DoubleStream asDoubleStream() {
        return mapToDouble(item -> item);
    }

    public DoubleStream mapToDouble(java.util.function.IntToDoubleFunction change) {
        double[] all = new double[items.length];
        for (int i = 0; i < all.length; i++) {
            all[i] = change.applyAsDouble(items[i]);
        }
        return DoubleStream.of(all);
    }

    public IntStream filter(IntPredicate test) {
        int[] left = new int[items.length];
        int count = 0;
        for (int item : items) {
            if (test.test(item)) {
                left[count++] = item;
            }
        }
        return new IntStream(Arrays.copyOf(left, count));
    }

    public IntStream map(IntUnaryOperator change) {
        int[] changed = new int[items.length];
        for (int i = 0; i < items.length; i++) {
            changed[i] = change.applyAsInt(items[i]);
        }
        return new IntStream(changed);
    }

    public <R> Stream<R> mapToObj(IntFunction<? extends R> change) {
        List<R> changed = new ArrayList<>(items.length);
        for (int item : items) {
            changed.add(change.apply(item));
        }
        return Stream.from(changed);
    }

    public Stream<Integer> boxed() {
        return mapToObj(Integer::valueOf);
    }

    public IntStream sorted() {
        int[] sorted = items.clone();
        Arrays.sort(sorted);
        return new IntStream(sorted);
    }

    public IntStream limit(long count) {
        return new IntStream(Arrays.copyOf(items, (int) Math.min(count, items.length)));
    }

    public void forEach(IntConsumer action) {
        for (int item : items) {
            action.accept(item);
        }
    }

    public int[] toArray() {
        return items.clone();
    }

    public int sum() {
        return reduce(0, (one, two) -> one + two);
    }

    public long count() {
        return items.length;
    }

    public int reduce(int start, IntBinaryOperator join) {
        int result = start;
        for (int item : items) {
            result = join.applyAsInt(result, item);
        }
        return result;
    }

    public OptionalDouble average() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of((double) sum() / items.length);
    }

    public OptionalInt min() {
        return items.length == 0 ? OptionalInt.empty() : OptionalInt.of(reduce(items[0], Math::min));
    }

    public OptionalInt max() {
        return items.length == 0 ? OptionalInt.empty() : OptionalInt.of(reduce(items[0], Math::max));
    }

    public OptionalInt findFirst() {
        return items.length == 0 ? OptionalInt.empty() : OptionalInt.of(items[0]);
    }

    public boolean anyMatch(IntPredicate test) {
        return filter(test).items.length > 0;
    }

    public boolean allMatch(IntPredicate test) {
        return filter(test).items.length == items.length;
    }

    public boolean noneMatch(IntPredicate test) {
        return !anyMatch(test);
    }
}
