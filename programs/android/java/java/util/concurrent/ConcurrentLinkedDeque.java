package java.util.concurrent;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Iterator;

public class ConcurrentLinkedDeque<E> extends ArrayDeque<E> {
    @Override
    public synchronized void addFirst(E item) {
        super.addFirst(item);
    }

    @Override
    public synchronized void addLast(E item) {
        super.addLast(item);
    }

    @Override
    public synchronized E pollFirst() {
        return super.pollFirst();
    }

    @Override
    public synchronized E pollLast() {
        return super.pollLast();
    }

    @Override
    public synchronized Iterator<E> iterator() {
        ArrayList<E> all = new ArrayList<>();
        for (Iterator<E> own = super.iterator(); own.hasNext();) {
            all.add(own.next());
        }
        return all.iterator();
    }
}
