package java.util.concurrent;

public class FutureTask<V> implements RunnableFuture<V> {
    private static final int WAITING = 0;
    private static final int DONE = 1;
    private static final int FAILED = 2;
    private static final int CANCELED = 3;

    private final Callable<V> task;
    private int state;
    private V result;
    private Throwable error;
    private Thread runner;

    public FutureTask(Callable<V> task) {
        this.task = java.util.Objects.requireNonNull(task);
    }

    public FutureTask(Runnable task, V result) {
        this(() -> {
            task.run();
            return result;
        });
    }

    protected void done() {
    }

    private void finish(int state, V result, Throwable error) {
        synchronized (this) {
            if (this.state != WAITING) {
                return;
            }
            this.state = state;
            this.result = result;
            this.error = error;
            runner = null;
            notifyAll();
        }
        done();
    }

    protected void set(V result) {
        finish(DONE, result, null);
    }

    protected void setException(Throwable error) {
        finish(FAILED, null, error);
    }

    @Override
    public void run() {
        synchronized (this) {
            if (state != WAITING || runner != null) {
                return;
            }
            runner = Thread.currentThread();
        }
        V value;
        try {
            value = task.call();
        } catch (Throwable error) {
            setException(error);
            return;
        }
        set(value);
    }

    /** Runs it, but it can run again. */
    boolean runAgain() {
        try {
            task.call();
            return !isDone();
        } catch (Throwable error) {
            setException(error);
            return false;
        }
    }

    @Override
    public boolean cancel(boolean interrupts) {
        synchronized (this) {
            if (state != WAITING) {
                return false;
            }
            if (interrupts && runner != null) {
                runner.interrupt();
            }
        }
        finish(CANCELED, null, null);
        return true;
    }

    @Override
    public synchronized boolean isCancelled() {
        return state == CANCELED;
    }

    @Override
    public synchronized boolean isDone() {
        return state != WAITING;
    }

    private V report() throws ExecutionException {
        if (state == CANCELED) {
            throw new CancellationException();
        }
        if (state == FAILED) {
            throw new ExecutionException(error);
        }
        return result;
    }

    @Override
    public synchronized V get() throws InterruptedException, ExecutionException {
        while (state == WAITING) {
            wait();
        }
        return report();
    }

    @Override
    public synchronized V get(long time, TimeUnit unit)
            throws InterruptedException, ExecutionException, TimeoutException {
        long end = System.nanoTime() + unit.toNanos(time);
        while (state == WAITING) {
            long rest = end - System.nanoTime();
            if (rest <= 0) {
                throw new TimeoutException();
            }
            wait(rest / 1000000 + 1);
        }
        return report();
    }
}
