package java.util;

public abstract class AbstractList<E> extends AbstractCollection<E> implements List<E> {
    /** Changes whenever items get added or removed. */
    protected transient int modCount;

    protected AbstractList() {
    }

    @Override
    public boolean add(E item) {
        add(size(), item);
        return true;
    }

    @Override
    public E set(int index, E item) {
        throw new UnsupportedOperationException();
    }

    @Override
    public void add(int index, E item) {
        throw new UnsupportedOperationException();
    }

    @Override
    public E remove(int index) {
        throw new UnsupportedOperationException();
    }

    @Override
    public int indexOf(Object item) {
        int place = 0;
        for (E own : this) {
            if (Objects.equals(own, item)) {
                return place;
            }
            place++;
        }
        return -1;
    }

    @Override
    public int lastIndexOf(Object item) {
        for (int i = size() - 1; i >= 0; i--) {
            if (Objects.equals(get(i), item)) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public void clear() {
        removeRange(0, size());
    }

    protected void removeRange(int start, int end) {
        for (int i = end - 1; i >= start; i--) {
            remove(i);
        }
    }

    @Override
    public boolean addAll(int index, Collection<? extends E> others) {
        int place = index;
        for (E other : others) {
            add(place++, other);
        }
        return !others.isEmpty();
    }

    @Override
    public Iterator<E> iterator() {
        return new Items(0);
    }

    @Override
    public ListIterator<E> listIterator() {
        return new Items(0);
    }

    @Override
    public ListIterator<E> listIterator(int index) {
        if (index < 0 || index > size()) {
            throw new IndexOutOfBoundsException("Index: " + index);
        }
        return new Items(index);
    }

    @Override
    public List<E> subList(int start, int end) {
        if (start < 0 || end > size() || start > end) {
            throw new IndexOutOfBoundsException("from " + start + " to " + end + " of " + size());
        }
        return new Part<>(this, start, end - start);
    }

    @Override
    public boolean equals(Object other) {
        if (other == this) {
            return true;
        }
        if (!(other instanceof List) || ((List<?>) other).size() != size()) {
            return false;
        }
        Iterator<?> others = ((List<?>) other).iterator();
        for (E item : this) {
            if (!Objects.equals(item, others.next())) {
                return false;
            }
        }
        return true;
    }

    @Override
    public int hashCode() {
        int hash = 1;
        for (E item : this) {
            hash = hash * 31 + Objects.hashCode(item);
        }
        return hash;
    }

    private class Items implements ListIterator<E> {
        private int next;
        private int last = -1;
        private int known = modCount;

        Items(int next) {
            this.next = next;
        }

        private void check() {
            if (known != modCount) {
                throw new ConcurrentModificationException();
            }
        }

        @Override
        public boolean hasNext() {
            return next < size();
        }

        @Override
        public E next() {
            check();
            if (next >= size()) {
                throw new NoSuchElementException();
            }
            last = next++;
            return get(last);
        }

        @Override
        public boolean hasPrevious() {
            return next > 0;
        }

        @Override
        public E previous() {
            check();
            if (next == 0) {
                throw new NoSuchElementException();
            }
            last = --next;
            return get(last);
        }

        @Override
        public int nextIndex() {
            return next;
        }

        @Override
        public int previousIndex() {
            return next - 1;
        }

        @Override
        public void remove() {
            check();
            if (last < 0) {
                throw new IllegalStateException();
            }
            AbstractList.this.remove(last);
            next -= last < next ? 1 : 0;
            last = -1;
            known = modCount;
        }

        @Override
        public void set(E item) {
            if (last < 0) {
                throw new IllegalStateException();
            }
            AbstractList.this.set(last, item);
        }

        @Override
        public void add(E item) {
            check();
            AbstractList.this.add(next++, item);
            last = -1;
            known = modCount;
        }
    }

    /** A part of another list, which changes together with that one. */
    private static class Part<E> extends AbstractList<E> {
        private final AbstractList<E> all;
        private final int start;
        private int size;

        Part(AbstractList<E> all, int start, int size) {
            this.all = all;
            this.start = start;
            this.size = size;
            modCount = all.modCount;
        }

        private int place(int index, int end) {
            if (modCount != all.modCount) {
                throw new ConcurrentModificationException();
            }
            if (index < 0 || index >= end) {
                throw new IndexOutOfBoundsException("Index: " + index + ", Size: " + size);
            }
            return start + index;
        }

        @Override
        public int size() {
            return size;
        }

        @Override
        public E get(int index) {
            return all.get(place(index, size));
        }

        @Override
        public E set(int index, E item) {
            return all.set(place(index, size), item);
        }

        @Override
        public void add(int index, E item) {
            all.add(place(index, size + 1), item);
            modCount = all.modCount;
            size++;
        }

        @Override
        public E remove(int index) {
            E item = all.remove(place(index, size));
            modCount = all.modCount;
            size--;
            return item;
        }
    }
}
