package java.util;

public interface Set<E> extends Collection<E> {
    static <E> Set<E> of(E... items) {
        return Collections.unmodifiableSet(new LinkedHashSet<>(Arrays.asList(items)));
    }

    static <E> Set<E> of() {
        return Collections.emptySet();
    }

    static <E> Set<E> of(E one) {
        return Collections.singleton(one);
    }

    static <E> Set<E> of(E one, E two) {
        return of((E[]) new Object[] {one, two});
    }

    static <E> Set<E> of(E one, E two, E three) {
        return of((E[]) new Object[] {one, two, three});
    }

    static <E> Set<E> copyOf(Collection<? extends E> items) {
        return Collections.unmodifiableSet(new LinkedHashSet<>(items));
    }
}
