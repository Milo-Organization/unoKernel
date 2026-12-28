package java.util.concurrent;

public class ScheduledThreadPoolExecutor extends ThreadPoolExecutor implements ScheduledExecutorService {
    private static class Task<V> extends FutureTask<V> implements ScheduledFuture<V> {
        private final ScheduledThreadPoolExecutor pool;
        private long time;
        private final long period;

        Task(ScheduledThreadPoolExecutor pool, Callable<V> task, long delay, long period) {
            super(task);
            this.pool = pool;
            this.period = period;
            time = System.nanoTime() + delay;
        }

        @Override
        public long getDelay(TimeUnit unit) {
            return unit.convert(time - System.nanoTime(), TimeUnit.NANOSECONDS);
        }

        @Override
        public int compareTo(Delayed other) {
            return Long.compare(time - ((Task<?>) other).time, 0);
        }

        @Override
        public void run() {
            if (period == 0) {
                super.run();
            } else if (!isDone() && runAgain() && !pool.isShutdown()) {
                time = period > 0 ? time + period : System.nanoTime() - period;
                pool.getQueue().add(this);
            }
        }
    }

    public ScheduledThreadPoolExecutor(int threads) {
        this(threads, Executors.defaultThreadFactory());
    }

    public ScheduledThreadPoolExecutor(int threads, ThreadFactory factory) {
        super(Math.max(threads, 1), Integer.MAX_VALUE, 0, TimeUnit.NANOSECONDS,
                (BlockingQueue<Runnable>) (BlockingQueue<?>) new DelayQueue<>(), factory);
    }

    private <V> ScheduledFuture<V> add(Callable<V> call, long delay, long period, TimeUnit unit) {
        Task<V> task = new Task<>(this, call, unit.toNanos(Math.max(delay, 0)), unit.toNanos(period));
        if (isShutdown()) {
            throw new RejectedExecutionException();
        }
        getQueue().add(task);
        startIdle();
        return task;
    }

    @Override
    public void execute(Runnable task) {
        schedule(task, 0, TimeUnit.NANOSECONDS);
    }

    /** Makes sure that a thread waits for the tasks. */
    private void startIdle() {
        if (getPoolSize() < getCorePoolSize()) {
            super.execute(new Task<>(this, () -> null, 0, 0));
        }
    }

    @Override
    public ScheduledFuture<?> schedule(Runnable task, long delay, TimeUnit unit) {
        return add(Executors.callable(task), delay, 0, unit);
    }

    @Override
    public <V> ScheduledFuture<V> schedule(Callable<V> task, long delay, TimeUnit unit) {
        return add(task, delay, 0, unit);
    }

    @Override
    public ScheduledFuture<?> scheduleAtFixedRate(Runnable task, long delay, long period, TimeUnit unit) {
        return add(Executors.callable(task), delay, period, unit);
    }

    @Override
    public ScheduledFuture<?> scheduleWithFixedDelay(Runnable task, long delay, long period, TimeUnit unit) {
        return add(Executors.callable(task), delay, -period, unit);
    }
}
