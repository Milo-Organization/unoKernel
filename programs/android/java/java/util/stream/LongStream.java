package java.util.stream;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.OptionalLong;
import java.util.OptionalDouble;
import java.util.function.LongBinaryOperator;
import java.util.function.LongConsumer;
import java.util.function.LongFunction;
import java.util.function.LongPredicate;
import java.util.function.LongUnaryOperator;

/** Numbers that go through several steps. */
public final class LongStream {
    private final long[] items;

    private LongStream(long[] items) {
        this.items = items;
    }

    public static LongStream of(long... items) {
        return new LongStream(items.clone());
    }

    public static LongStream empty() {
        return new LongStream(new long[0]);
    }

    public static LongStream range(long start, long end) {
        long[] items = new long[(int) Math.max(end - start, 0)];
        for (int i = 0; i < items.length; i++) {
            items[i] = start + i;
        }
        return new LongStream(items);
    }

    public static LongStream rangeClosed(long start, long end) {
        return range(start, end + 1);
    }

    public LongStream filter(LongPredicate test) {
        long[] left = new long[items.length];
        int count = 0;
        for (long item : items) {
            if (test.test(item)) {
                left[count++] = item;
            }
        }
        return new LongStream(Arrays.copyOf(left, count));
    }

    public LongStream map(LongUnaryOperator change) {
        long[] changed = new long[items.length];
        for (int i = 0; i < items.length; i++) {
            changed[i] = change.applyAsLong(items[i]);
        }
        return new LongStream(changed);
    }

    public <R> Stream<R> mapToObj(LongFunction<? extends R> change) {
        List<R> changed = new ArrayList<>(items.length);
        for (long item : items) {
            changed.add(change.apply(item));
        }
        return Stream.from(changed);
    }

    public Stream<Long> boxed() {
        return mapToObj(Long::valueOf);
    }

    public LongStream sorted() {
        long[] sorted = items.clone();
        Arrays.sort(sorted);
        return new LongStream(sorted);
    }

    public LongStream limit(long count) {
        return new LongStream(Arrays.copyOf(items, (int) Math.min(count, items.length)));
    }

    public void forEach(LongConsumer action) {
        for (long item : items) {
            action.accept(item);
        }
    }

    public long[] toArray() {
        return items.clone();
    }

    public long sum() {
        return reduce(0, (one, two) -> one + two);
    }

    public long count() {
        return items.length;
    }

    public long reduce(long start, LongBinaryOperator join) {
        long result = start;
        for (long item : items) {
            result = join.applyAsLong(result, item);
        }
        return result;
    }

    public OptionalDouble average() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of((double) sum() / items.length);
    }

    public OptionalLong min() {
        return items.length == 0 ? OptionalLong.empty() : OptionalLong.of(reduce(items[0], Math::min));
    }

    public OptionalLong max() {
        return items.length == 0 ? OptionalLong.empty() : OptionalLong.of(reduce(items[0], Math::max));
    }

    public OptionalLong findFirst() {
        return items.length == 0 ? OptionalLong.empty() : OptionalLong.of(items[0]);
    }

    public boolean anyMatch(LongPredicate test) {
        return filter(test).items.length > 0;
    }

    public boolean allMatch(LongPredicate test) {
        return filter(test).items.length == items.length;
    }

    public boolean noneMatch(LongPredicate test) {
        return !anyMatch(test);
    }
}
