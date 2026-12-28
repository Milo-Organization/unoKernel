package java.util;

/** A row that is fast on both ends. The items go around in the array. */
public class ArrayDeque<E> extends AbstractCollection<E> implements Deque<E>, Cloneable, java.io.Serializable {
    private Object[] items;
    private int start;
    private int size;

    public ArrayDeque() {
        this(16);
    }

    public ArrayDeque(int room) {
        items = new Object[Math.max(room, 4)];
    }

    public ArrayDeque(Collection<? extends E> others) {
        this(others.size() + 1);
        addAll(others);
    }

    private int place(int index) {
        int place = start + index;
        return place >= items.length ? place - items.length : place;
    }

    private void makeRoom(E item) {
        if (item == null) {
            throw new NullPointerException("the row has no place for nothing");
        }
        if (size == items.length) {
            Object[] larger = new Object[size * 2];
            System.arraycopy(items, start, larger, 0, size - start);
            System.arraycopy(items, 0, larger, size - start, start);
            items = larger;
            start = 0;
        }
    }

    @Override
    public int size() {
        return size;
    }

    @Override
    public void addFirst(E item) {
        makeRoom(item);
        start = start == 0 ? items.length - 1 : start - 1;
        items[start] = item;
        size++;
    }

    @Override
    public void addLast(E item) {
        makeRoom(item);
        items[place(size)] = item;
        size++;
    }

    @Override
    public E pollFirst() {
        if (size == 0) {
            return null;
        }
        E item = (E) items[start];
        items[start] = null;
        start = place(1);
        size--;
        return item;
    }

    @Override
    public E pollLast() {
        if (size == 0) {
            return null;
        }
        int place = place(size - 1);
        E item = (E) items[place];
        items[place] = null;
        size--;
        return item;
    }

    @Override
    public E peekFirst() {
        return size == 0 ? null : (E) items[start];
    }

    @Override
    public E peekLast() {
        return size == 0 ? null : (E) items[place(size - 1)];
    }

    private void removeAt(int index) {
        for (int i = index; i < size - 1; i++) {
            items[place(i)] = items[place(i + 1)];
        }
        items[place(size - 1)] = null;
        size--;
    }

    private class Items implements Iterator<E> {
        private int next;
        private final boolean isBackwards;

        Items(boolean isBackwards) {
            this.isBackwards = isBackwards;
            next = isBackwards ? size - 1 : 0;
        }

        @Override
        public boolean hasNext() {
            return isBackwards ? next >= 0 : next < size;
        }

        @Override
        public E next() {
            if (!hasNext()) {
                throw new NoSuchElementException();
            }
            E item = (E) items[place(next)];
            next += isBackwards ? -1 : 1;
            return item;
        }

        @Override
        public void remove() {
            next -= isBackwards ? 0 : 1;
            removeAt(isBackwards ? next + 1 : next);
        }
    }

    @Override
    public Iterator<E> iterator() {
        return new Items(false);
    }

    @Override
    public Iterator<E> descendingIterator() {
        return new Items(true);
    }

    @Override
    public void clear() {
        items = new Object[16];
        start = 0;
        size = 0;
    }

    public ArrayDeque<E> clone() {
        return new ArrayDeque<>(this);
    }

    private E existing(E item) {
        if (item == null) {
            throw new NoSuchElementException();
        }
        return item;
    }

    @Override
    public boolean add(E item) {
        addLast(item);
        return true;
    }

    @Override
    public boolean offer(E item) {
        return add(item);
    }

    @Override
    public boolean offerFirst(E item) {
        addFirst(item);
        return true;
    }

    @Override
    public boolean offerLast(E item) {
        return add(item);
    }

    @Override
    public E remove() {
        return existing(pollFirst());
    }

    @Override
    public E removeFirst() {
        return existing(pollFirst());
    }

    @Override
    public E removeLast() {
        return existing(pollLast());
    }

    @Override
    public E poll() {
        return pollFirst();
    }

    @Override
    public E element() {
        return existing(peekFirst());
    }

    @Override
    public E getFirst() {
        return existing(peekFirst());
    }

    @Override
    public E getLast() {
        return existing(peekLast());
    }

    @Override
    public E peek() {
        return peekFirst();
    }

    @Override
    public void push(E item) {
        addFirst(item);
    }

    @Override
    public E pop() {
        return existing(pollFirst());
    }

    @Override
    public boolean removeFirstOccurrence(Object item) {
        return remove(item);
    }

    @Override
    public boolean removeLastOccurrence(Object item) {
        for (Iterator<E> all = descendingIterator(); all.hasNext();) {
            if (Objects.equals(all.next(), item)) {
                all.remove();
                return true;
            }
        }
        return false;
    }
}
