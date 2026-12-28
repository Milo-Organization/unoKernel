package java.util;

import java.util.function.UnaryOperator;

public interface List<E> extends Collection<E> {
    E get(int index);

    E set(int index, E item);

    void add(int index, E item);

    E remove(int index);

    int indexOf(Object item);

    int lastIndexOf(Object item);

    boolean addAll(int index, Collection<? extends E> others);

    ListIterator<E> listIterator();

    ListIterator<E> listIterator(int index);

    List<E> subList(int start, int end);

    default void replaceAll(UnaryOperator<E> change) {
        for (ListIterator<E> all = listIterator(); all.hasNext();) {
            all.set(change.apply(all.next()));
        }
    }

    default void sort(Comparator<? super E> order) {
        Object[] items = toArray();
        Arrays.sort((E[]) items, order);
        ListIterator<E> all = listIterator();
        for (Object item : items) {
            all.next();
            all.set((E) item);
        }
    }

    default E getFirst() {
        if (isEmpty()) {
            throw new NoSuchElementException();
        }
        return get(0);
    }

    default E getLast() {
        if (isEmpty()) {
            throw new NoSuchElementException();
        }
        return get(size() - 1);
    }

    static <E> List<E> of(E... items) {
        for (E item : items) {
            Objects.requireNonNull(item);
        }
        return Collections.unmodifiableList(new ArrayList<>(Arrays.asList(items)));
    }

    static <E> List<E> of() {
        return Collections.emptyList();
    }

    static <E> List<E> of(E one) {
        return Collections.singletonList(Objects.requireNonNull(one));
    }

    static <E> List<E> of(E one, E two) {
        return of((E[]) new Object[] {one, two});
    }

    static <E> List<E> of(E one, E two, E three) {
        return of((E[]) new Object[] {one, two, three});
    }

    static <E> List<E> of(E one, E two, E three, E four) {
        return of((E[]) new Object[] {one, two, three, four});
    }

    static <E> List<E> of(E one, E two, E three, E four, E five) {
        return of((E[]) new Object[] {one, two, three, four, five});
    }

    static <E> List<E> copyOf(Collection<? extends E> items) {
        return Collections.unmodifiableList(new ArrayList<>(items));
    }
}
