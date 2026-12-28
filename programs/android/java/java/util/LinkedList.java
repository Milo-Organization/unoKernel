package java.util;

/** Has all methods that lists and rows have. Inside, it is an array. */
public class LinkedList<E> extends ArrayList<E> implements Deque<E> {
    public LinkedList() {
    }

    public LinkedList(Collection<? extends E> others) {
        super(others);
    }

    @Override
    public void addFirst(E item) {
        add(0, item);
    }

    @Override
    public void addLast(E item) {
        super.add(item);
    }

    @Override
    public E pollFirst() {
        return isEmpty() ? null : remove(0);
    }

    @Override
    public E pollLast() {
        return isEmpty() ? null : remove(size() - 1);
    }

    @Override
    public E peekFirst() {
        return isEmpty() ? null : get(0);
    }

    @Override
    public E peekLast() {
        return isEmpty() ? null : get(size() - 1);
    }

    @Override
    public Iterator<E> descendingIterator() {
        ListIterator<E> all = listIterator(size());
        return new Iterator<E>() {
            @Override
            public boolean hasNext() {
                return all.hasPrevious();
            }

            @Override
            public E next() {
                return all.previous();
            }

            @Override
            public void remove() {
                all.remove();
            }
        };
    }

    @Override
    public Object clone() {
        return new LinkedList<>(this);
    }

    private E existing(E item) {
        if (item == null && isEmpty()) {
            throw new NoSuchElementException();
        }
        return item;
    }

    @Override
    public boolean add(E item) {
        super.add(item);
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
