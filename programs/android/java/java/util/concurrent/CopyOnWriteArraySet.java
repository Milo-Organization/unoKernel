package java.util.concurrent;

import java.util.AbstractSet;
import java.util.Iterator;

public class CopyOnWriteArraySet<E> extends AbstractSet<E> {
    private final CopyOnWriteArrayList<E> items = new CopyOnWriteArrayList<>();

    @Override
    public int size() {
        return items.size();
    }

    @Override
    public boolean contains(Object item) {
        return items.contains(item);
    }

    @Override
    public boolean add(E item) {
        return items.addIfAbsent(item);
    }

    @Override
    public boolean remove(Object item) {
        return items.remove(item);
    }

    @Override
    public void clear() {
        items.clear();
    }

    @Override
    public Iterator<E> iterator() {
        return items.iterator();
    }
}
