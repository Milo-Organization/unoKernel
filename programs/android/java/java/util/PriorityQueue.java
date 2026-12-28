package java.util;

/** The smallest item always comes first. */
public class PriorityQueue<E> extends AbstractQueue<E> implements java.io.Serializable {
    private Object[] items;
    private int size;
    private final Comparator<? super E> order;

    public PriorityQueue() {
        this(11, null);
    }

    public PriorityQueue(int room) {
        this(room, null);
    }

    public PriorityQueue(Comparator<? super E> order) {
        this(11, order);
    }

    public PriorityQueue(int room, Comparator<? super E> order) {
        items = new Object[Math.max(room, 4)];
        this.order = order;
    }

    public PriorityQueue(Collection<? extends E> others) {
        this(others.size() + 1, null);
        addAll(others);
    }

    private boolean isLess(Object one, Object two) {
        return (order != null ? order.compare((E) one, (E) two) : ((Comparable<Object>) one).compareTo(two)) < 0;
    }

    private void swap(int one, int two) {
        Object item = items[one];
        items[one] = items[two];
        items[two] = item;
    }

    private void rise(int from) {
        int place = from;
        while (place > 0 && isLess(items[place], items[(place - 1) / 2])) {
            swap(place, (place - 1) / 2);
            place = (place - 1) / 2;
        }
    }

    private void sink(int from) {
        int place = from;
        while (place * 2 + 1 < size) {
            int child = place * 2 + 1;
            if (child + 1 < size && isLess(items[child + 1], items[child])) {
                child++;
            }
            if (!isLess(items[child], items[place])) {
                return;
            }
            swap(place, child);
            place = child;
        }
    }

    @Override
    public boolean offer(E item) {
        if (item == null) {
            throw new NullPointerException();
        }
        if (size == items.length) {
            items = Arrays.copyOf(items, size * 2);
        }
        items[size] = item;
        rise(size++);
        return true;
    }

    private E removeAt(int place) {
        E item = (E) items[place];
        items[place] = items[--size];
        items[size] = null;
        if (place < size) {
            sink(place);
            rise(place);
        }
        return item;
    }

    @Override
    public E poll() {
        return size == 0 ? null : removeAt(0);
    }

    @Override
    public E peek() {
        return size == 0 ? null : (E) items[0];
    }

    @Override
    public int size() {
        return size;
    }

    @Override
    public boolean remove(Object item) {
        for (int i = 0; i < size; i++) {
            if (items[i].equals(item)) {
                removeAt(i);
                return true;
            }
        }
        return false;
    }

    public Comparator<? super E> comparator() {
        return order;
    }

    @Override
    public Iterator<E> iterator() {
        return new Iterator<E>() {
            private int next;

            @Override
            public boolean hasNext() {
                return next < size;
            }

            @Override
            public E next() {
                if (next >= size) {
                    throw new NoSuchElementException();
                }
                return (E) items[next++];
            }

            @Override
            public void remove() {
                removeAt(--next);
            }
        };
    }
}
