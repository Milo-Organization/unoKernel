package java.util;

/** Goes through an array. */
final class Iterators<E> implements Iterator<E> {
    private final E[] items;
    private int next;

    Iterators(E[] items) {
        this.items = items;
    }

    @Override
    public boolean hasNext() {
        return next < items.length;
    }

    @Override
    public E next() {
        if (next >= items.length) {
            throw new NoSuchElementException();
        }
        return items[next++];
    }
}
