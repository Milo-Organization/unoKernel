package java.util.concurrent;

/** Only takes something while another thread waits for it. */
public class SynchronousQueue<E> extends LinkedBlockingQueue<E> {
    private int waiting;

    public SynchronousQueue() {
        super(Integer.MAX_VALUE);
    }

    @Override
    public synchronized boolean offer(E item) {
        return waiting > items.size() && super.offer(item);
    }

    @Override
    public synchronized E take() throws InterruptedException {
        waiting++;
        notifyAll();
        try {
            return super.take();
        } finally {
            waiting--;
        }
    }

    @Override
    public synchronized E poll(long time, TimeUnit unit) throws InterruptedException {
        waiting++;
        notifyAll();
        try {
            return super.poll(time, unit);
        } finally {
            waiting--;
        }
    }
}
