package java.util.concurrent;

import java.util.AbstractQueue;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Iterator;
import java.util.Queue;

/** A row that threads can wait for. Others only differ in the row inside. */
public class LinkedBlockingQueue<E> extends AbstractQueue<E> implements BlockingQueue<E>, java.io.Serializable {
    final Queue<E> items;
    private final int most;

    LinkedBlockingQueue(Queue<E> items, int most) {
        this.items = items;
        this.most = most;
    }

    public LinkedBlockingQueue() {
        this(Integer.MAX_VALUE);
    }

    public LinkedBlockingQueue(int most) {
        this(new ArrayDeque<>(), most);
    }

    public LinkedBlockingQueue(Collection<? extends E> others) {
        this();
        addAll(others);
    }

    /** How many nanoseconds the first item still has to wait. */
    long rest() {
        return 0;
    }

    @Override
    public synchronized boolean offer(E item) {
        if (items.size() >= most) {
            return false;
        }
        items.add(item);
        notifyAll();
        return true;
    }

    @Override
    public synchronized void put(E item) throws InterruptedException {
        while (!offer(item)) {
            wait();
        }
    }

    @Override
    public synchronized boolean offer(E item, long time, TimeUnit unit) throws InterruptedException {
        long end = System.nanoTime() + unit.toNanos(time);
        while (!offer(item)) {
            long rest = end - System.nanoTime();
            if (rest <= 0) {
                return false;
            }
            wait(rest / 1000000 + 1);
        }
        return true;
    }

    @Override
    public synchronized E poll() {
        if (items.isEmpty() || rest() > 0) {
            return null;
        }
        E item = items.poll();
        notifyAll();
        return item;
    }

    @Override
    public synchronized E take() throws InterruptedException {
        while (true) {
            if (Thread.interrupted()) {
                throw new InterruptedException();
            }
            E item = poll();
            if (item != null) {
                return item;
            }
            wait(items.isEmpty() ? 0 : rest() / 1000000 + 1);
        }
    }

    @Override
    public synchronized E poll(long time, TimeUnit unit) throws InterruptedException {
        long start = System.nanoTime();
        long all = unit.toNanos(time);
        while (true) {
            E item = poll();
            long rest = all - (System.nanoTime() - start);
            if (item != null || rest <= 0) {
                return item;
            }
            wait((items.isEmpty() ? rest : Math.min(rest, rest())) / 1000000 + 1);
        }
    }

    @Override
    public synchronized E peek() {
        return items.peek();
    }

    @Override
    public synchronized int size() {
        return items.size();
    }

    @Override
    public int remainingCapacity() {
        return most - size();
    }

    @Override
    public synchronized boolean remove(Object item) {
        boolean wasThere = items.remove(item);
        notifyAll();
        return wasThere;
    }

    @Override
    public synchronized void clear() {
        items.clear();
        notifyAll();
    }

    @Override
    public int drainTo(Collection<? super E> to) {
        return drainTo(to, Integer.MAX_VALUE);
    }

    @Override
    public synchronized int drainTo(Collection<? super E> to, int most) {
        int count = 0;
        while (count < most && !items.isEmpty()) {
            to.add(items.poll());
            count++;
        }
        notifyAll();
        return count;
    }

    @Override
    public synchronized Iterator<E> iterator() {
        return new ArrayList<>(items).iterator();
    }
}
