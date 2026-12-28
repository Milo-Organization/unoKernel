package java.util.concurrent;

import java.util.ArrayList;
import java.util.List;

public class ThreadPoolExecutor extends AbstractExecutorService {
    /** Refuses tasks with an error. */
    public static class AbortPolicy implements RejectedExecutionHandler {
        @Override
        public void rejectedExecution(Runnable task, ThreadPoolExecutor pool) {
            throw new RejectedExecutionException("Task " + task + " rejected");
        }
    }

    public static class DiscardPolicy implements RejectedExecutionHandler {
        @Override
        public void rejectedExecution(Runnable task, ThreadPoolExecutor pool) {
        }
    }

    public static class CallerRunsPolicy implements RejectedExecutionHandler {
        @Override
        public void rejectedExecution(Runnable task, ThreadPoolExecutor pool) {
            task.run();
        }
    }

    private int least;
    private int most;
    private final long patience;
    private final BlockingQueue<Runnable> tasks;
    private final ThreadFactory factory;
    private final RejectedExecutionHandler refusal;
    private final List<Thread> threads = new ArrayList<>();
    private int idle;
    private boolean isClosed;
    private boolean leavesAll;
    private long done;

    public ThreadPoolExecutor(int least, int most, long patience, TimeUnit unit, BlockingQueue<Runnable> tasks) {
        this(least, most, patience, unit, tasks, Executors.defaultThreadFactory(), new AbortPolicy());
    }

    public ThreadPoolExecutor(int least, int most, long patience, TimeUnit unit, BlockingQueue<Runnable> tasks,
            ThreadFactory factory) {
        this(least, most, patience, unit, tasks, factory, new AbortPolicy());
    }

    public ThreadPoolExecutor(int least, int most, long patience, TimeUnit unit, BlockingQueue<Runnable> tasks,
            ThreadFactory factory, RejectedExecutionHandler refusal) {
        this.least = least;
        this.most = most;
        this.patience = unit.toNanos(patience);
        this.tasks = tasks;
        this.factory = factory;
        this.refusal = refusal;
    }

    protected void beforeExecute(Thread thread, Runnable task) {
    }

    protected void afterExecute(Runnable task, Throwable error) {
    }

    protected void terminated() {
    }

    @Override
    public void execute(Runnable task) {
        boolean isRefused;
        synchronized (this) {
            isRefused = isClosed;
            if (!isRefused) {
                if (threads.size() < least) {
                    start(task);
                } else if (!tasks.offer(task)) {
                    if (threads.size() < most) {
                        start(task);
                    } else {
                        isRefused = true;
                    }
                } else if (threads.isEmpty()) {
                    start(null);
                }
            }
        }
        if (isRefused) {
            refusal.rejectedExecution(task, this);
        }
    }

    private void start(Runnable first) {
        Thread thread = factory.newThread(() -> work(first));
        threads.add(thread);
        thread.start();
    }

    private Runnable next() {
        while (true) {
            boolean canLeave;
            synchronized (this) {
                if (isClosed && tasks.isEmpty()) {
                    return null;
                }
                canLeave = leavesAll || threads.size() > least;
            }
            try {
                Runnable task = canLeave ? tasks.poll(patience, TimeUnit.NANOSECONDS) : tasks.take();
                if (task != null) {
                    return task;
                }
                return null;
            } catch (InterruptedException error) {
                // Someone closed it, or a task was interrupted too late.
            }
        }
    }

    private void work(Runnable first) {
        try {
            for (Runnable task = first != null ? first : next(); task != null; task = next()) {
                beforeExecute(Thread.currentThread(), task);
                Throwable wrong = null;
                try {
                    task.run();
                } catch (Throwable error) {
                    wrong = error;
                    throw error;
                } finally {
                    afterExecute(task, wrong);
                    done++;
                }
            }
        } finally {
            boolean isLast;
            synchronized (this) {
                threads.remove(Thread.currentThread());
                isLast = isClosed && threads.isEmpty();
                notifyAll();
            }
            if (isLast) {
                terminated();
            }
        }
    }

    @Override
    public synchronized void shutdown() {
        isClosed = true;
        if (tasks.isEmpty()) {
            for (Thread thread : threads) {
                thread.interrupt();
            }
        }
        notifyAll();
    }

    @Override
    public synchronized List<Runnable> shutdownNow() {
        List<Runnable> left = new ArrayList<>();
        tasks.drainTo(left);
        isClosed = true;
        for (Thread thread : threads) {
            thread.interrupt();
        }
        notifyAll();
        return left;
    }

    @Override
    public synchronized boolean isShutdown() {
        return isClosed;
    }

    @Override
    public synchronized boolean isTerminated() {
        return isClosed && threads.isEmpty();
    }

    @Override
    public synchronized boolean awaitTermination(long time, TimeUnit unit) throws InterruptedException {
        long end = System.nanoTime() + unit.toNanos(time);
        while (!isTerminated()) {
            long rest = end - System.nanoTime();
            if (rest <= 0) {
                return false;
            }
            wait(rest / 1000000 + 1);
        }
        return true;
    }

    public BlockingQueue<Runnable> getQueue() {
        return tasks;
    }

    public synchronized int getPoolSize() {
        return threads.size();
    }

    public int getActiveCount() {
        return getPoolSize();
    }

    public int getCorePoolSize() {
        return least;
    }

    public void setCorePoolSize(int size) {
        least = size;
    }

    public int getMaximumPoolSize() {
        return most;
    }

    public void setMaximumPoolSize(int size) {
        most = size;
    }

    public long getCompletedTaskCount() {
        return done;
    }

    public void allowCoreThreadTimeOut(boolean leavesAll) {
        this.leavesAll = leavesAll;
    }

    public boolean remove(Runnable task) {
        return tasks.remove(task);
    }
}
