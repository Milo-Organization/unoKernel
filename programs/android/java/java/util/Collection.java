package java.util;

import java.util.function.IntFunction;
import java.util.function.Predicate;
import java.util.stream.Stream;

public interface Collection<E> extends Iterable<E> {
    int size();

    boolean isEmpty();

    boolean contains(Object item);

    Object[] toArray();

    <T> T[] toArray(T[] array);

    boolean add(E item);

    boolean remove(Object item);

    boolean containsAll(Collection<?> others);

    boolean addAll(Collection<? extends E> others);

    boolean removeAll(Collection<?> others);

    boolean retainAll(Collection<?> others);

    void clear();

    boolean equals(Object other);

    int hashCode();

    default <T> T[] toArray(IntFunction<T[]> make) {
        return toArray(make.apply(0));
    }

    default boolean removeIf(Predicate<? super E> test) {
        boolean isChanged = false;
        for (Iterator<E> all = iterator(); all.hasNext();) {
            if (test.test(all.next())) {
                all.remove();
                isChanged = true;
            }
        }
        return isChanged;
    }

    default Stream<E> stream() {
        return Stream.from(new ArrayList<>(this));
    }

    default Stream<E> parallelStream() {
        return stream();
    }
}
