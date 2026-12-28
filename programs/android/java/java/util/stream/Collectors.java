package java.util.stream;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.BinaryOperator;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.function.Supplier;

public final class Collectors {
    private Collectors() {
    }

    public static <T> Collector<T, ?, List<T>> toList() {
        return new Collector<T, Object, List<T>>(ArrayList::new);
    }

    public static <T> Collector<T, ?, Set<T>> toSet() {
        return new Collector<T, Object, Set<T>>(LinkedHashSet::new);
    }

    public static <T, C extends Collection<T>> Collector<T, ?, C> toCollection(Supplier<C> make) {
        return new Collector<T, Object, C>(items -> {
            C all = make.get();
            all.addAll(items);
            return all;
        });
    }

    public static Collector<CharSequence, ?, String> joining() {
        return joining("", "", "");
    }

    public static Collector<CharSequence, ?, String> joining(CharSequence between) {
        return joining(between, "", "");
    }

    public static Collector<CharSequence, ?, String> joining(CharSequence between, CharSequence start,
            CharSequence end) {
        return new Collector<CharSequence, Object, String>(items -> start + String.join(between, items) + end);
    }

    public static <T, K, V> Collector<T, ?, Map<K, V>> toMap(Function<? super T, ? extends K> key,
            Function<? super T, ? extends V> value) {
        return toMap(key, value, (one, two) -> {
            throw new IllegalStateException("Duplicate key for " + one + " and " + two);
        });
    }

    public static <T, K, V> Collector<T, ?, Map<K, V>> toMap(Function<? super T, ? extends K> key,
            Function<? super T, ? extends V> value, BinaryOperator<V> join) {
        return new Collector<T, Object, Map<K, V>>(items -> {
            Map<K, V> map = new HashMap<>();
            for (T item : items) {
                map.merge(key.apply(item), value.apply(item), join);
            }
            return map;
        });
    }

    public static <T, K> Collector<T, ?, Map<K, List<T>>> groupingBy(Function<? super T, ? extends K> key) {
        return groupingBy(key, toList());
    }

    public static <T, K, A, D> Collector<T, ?, Map<K, D>> groupingBy(Function<? super T, ? extends K> key,
            Collector<? super T, A, D> inner) {
        return new Collector<T, Object, Map<K, D>>(items -> {
            Map<K, List<T>> groups = new HashMap<>();
            for (T item : items) {
                groups.computeIfAbsent(key.apply(item), any -> new ArrayList<>()).add(item);
            }
            Map<K, D> map = new HashMap<>();
            for (Map.Entry<K, List<T>> entry : groups.entrySet()) {
                map.put(entry.getKey(), ((Collector<T, A, D>) inner).make.apply(entry.getValue()));
            }
            return map;
        });
    }

    public static <T> Collector<T, ?, Map<Boolean, List<T>>> partitioningBy(Predicate<? super T> test) {
        return new Collector<T, Object, Map<Boolean, List<T>>>(items -> {
            Map<Boolean, List<T>> map = new HashMap<>();
            map.put(false, new ArrayList<>());
            map.put(true, new ArrayList<>());
            for (T item : items) {
                map.get(test.test(item)).add(item);
            }
            return map;
        });
    }

    public static <T> Collector<T, ?, Long> counting() {
        return new Collector<T, Object, Long>(items -> (long) items.size());
    }

    public static <T, U, A, R> Collector<T, ?, R> mapping(Function<? super T, ? extends U> change,
            Collector<? super U, A, R> inner) {
        return new Collector<T, Object, R>(items -> {
            List<U> changed = new ArrayList<>();
            for (T item : items) {
                changed.add(change.apply(item));
            }
            return ((Collector<U, A, R>) inner).make.apply(changed);
        });
    }
}
