package java.util.concurrent;

import java.util.AbstractList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Iterator;
import java.util.RandomAccess;

public class CopyOnWriteArrayList<E> extends AbstractList<E> implements RandomAccess, java.io.Serializable {
    private volatile Object[] items = new Object[0];

    public CopyOnWriteArrayList() {
    }

    public CopyOnWriteArrayList(Collection<? extends E> others) {
        items = Arrays.copyOf(others.toArray(), others.size(), Object[].class);
    }

    @Override
    public int size() {
        return items.length;
    }

    @Override
    public E get(int index) {
        return (E) items[index];
    }

    @Override
    public synchronized E set(int index, E item) {
        Object[] all = items.clone();
        all[index] = item;
        E old = (E) items[index];
        items = all;
        return old;
    }

    @Override
    public synchronized boolean add(E item) {
        Object[] all = Arrays.copyOf(items, items.length + 1);
        all[items.length] = item;
        items = all;
        return true;
    }

    @Override
    public synchronized void add(int index, E item) {
        Object[] all = Arrays.copyOf(items, items.length + 1);
        System.arraycopy(items, index, all, index + 1, items.length - index);
        all[index] = item;
        items = all;
    }

    public synchronized boolean addIfAbsent(E item) {
        return !contains(item) && add(item);
    }

    @Override
    public synchronized E remove(int index) {
        E old = (E) items[index];
        Object[] all = Arrays.copyOf(items, items.length - 1);
        System.arraycopy(items, index + 1, all, index, all.length - index);
        items = all;
        return old;
    }

    @Override
    public synchronized boolean remove(Object item) {
        int place = indexOf(item);
        if (place >= 0) {
            remove(place);
        }
        return place >= 0;
    }

    @Override
    public synchronized void clear() {
        items = new Object[0];
    }

    @Override
    public Object[] toArray() {
        return items.clone();
    }

    /** Goes through the items as they are now. */
    @Override
    public Iterator<E> iterator() {
        Object[] all = items;
        return new Iterator<E>() {
            private int next;

            @Override
            public boolean hasNext() {
                return next < all.length;
            }

            @Override
            public E next() {
                if (next >= all.length) {
                    throw new java.util.NoSuchElementException();
                }
                return (E) all[next++];
            }
        };
    }
}
