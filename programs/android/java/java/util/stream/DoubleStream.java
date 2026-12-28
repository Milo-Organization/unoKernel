package java.util.stream;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.OptionalDouble;
import java.util.OptionalDouble;
import java.util.function.DoubleBinaryOperator;
import java.util.function.DoubleConsumer;
import java.util.function.DoubleFunction;
import java.util.function.DoublePredicate;
import java.util.function.DoubleUnaryOperator;

/** Numbers that go through several steps. */
public final class DoubleStream {
    private final double[] items;

    private DoubleStream(double[] items) {
        this.items = items;
    }

    public static DoubleStream of(double... items) {
        return new DoubleStream(items.clone());
    }

    public static DoubleStream empty() {
        return new DoubleStream(new double[0]);
    }

    public DoubleStream filter(DoublePredicate test) {
        double[] left = new double[items.length];
        int count = 0;
        for (double item : items) {
            if (test.test(item)) {
                left[count++] = item;
            }
        }
        return new DoubleStream(Arrays.copyOf(left, count));
    }

    public DoubleStream map(DoubleUnaryOperator change) {
        double[] changed = new double[items.length];
        for (int i = 0; i < items.length; i++) {
            changed[i] = change.applyAsDouble(items[i]);
        }
        return new DoubleStream(changed);
    }

    public <R> Stream<R> mapToObj(DoubleFunction<? extends R> change) {
        List<R> changed = new ArrayList<>(items.length);
        for (double item : items) {
            changed.add(change.apply(item));
        }
        return Stream.from(changed);
    }

    public Stream<Double> boxed() {
        return mapToObj(Double::valueOf);
    }

    public DoubleStream sorted() {
        double[] sorted = items.clone();
        Arrays.sort(sorted);
        return new DoubleStream(sorted);
    }

    public DoubleStream limit(long count) {
        return new DoubleStream(Arrays.copyOf(items, (int) Math.min(count, items.length)));
    }

    public void forEach(DoubleConsumer action) {
        for (double item : items) {
            action.accept(item);
        }
    }

    public double[] toArray() {
        return items.clone();
    }

    public double sum() {
        return reduce(0, (one, two) -> one + two);
    }

    public long count() {
        return items.length;
    }

    public double reduce(double start, DoubleBinaryOperator join) {
        double result = start;
        for (double item : items) {
            result = join.applyAsDouble(result, item);
        }
        return result;
    }

    public OptionalDouble average() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of((double) sum() / items.length);
    }

    public OptionalDouble min() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of(reduce(items[0], Math::min));
    }

    public OptionalDouble max() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of(reduce(items[0], Math::max));
    }

    public OptionalDouble findFirst() {
        return items.length == 0 ? OptionalDouble.empty() : OptionalDouble.of(items[0]);
    }

    public boolean anyMatch(DoublePredicate test) {
        return filter(test).items.length > 0;
    }

    public boolean allMatch(DoublePredicate test) {
        return filter(test).items.length == items.length;
    }

    public boolean noneMatch(DoublePredicate test) {
        return !anyMatch(test);
    }
}
