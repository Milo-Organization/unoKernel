package java.util;

public class Timer {
    private final PriorityQueue<TimerTask> tasks = new PriorityQueue<>((one, two) -> Long.compare(one.time, two.time));
    private boolean isCanceled;

    public Timer() {
        this("Timer", false);
    }

    public Timer(boolean isDaemon) {
        this("Timer", isDaemon);
    }

    public Timer(String name) {
        this(name, false);
    }

    public Timer(String name, boolean isDaemon) {
        Thread thread = new Thread(this::work, name);
        thread.setDaemon(isDaemon);
        thread.start();
    }

    private void work() {
        while (true) {
            TimerTask task;
            synchronized (tasks) {
                try {
                    if (isCanceled) {
                        return;
                    }
                    task = tasks.peek();
                    long rest = task == null ? 0 : task.time - System.currentTimeMillis();
                    if (task == null || rest > 0) {
                        tasks.wait(rest);
                        continue;
                    }
                } catch (InterruptedException error) {
                    return;
                }
                tasks.poll();
                if (task.isCanceled) {
                    continue;
                }
                if (task.period > 0) {
                    task.time += task.period;
                    tasks.add(task);
                }
            }
            task.run();
        }
    }

    private void add(TimerTask task, long time, long period) {
        synchronized (tasks) {
            if (isCanceled) {
                throw new IllegalStateException("Timer was canceled");
            }
            task.time = time;
            task.period = period;
            tasks.add(task);
            tasks.notifyAll();
        }
    }

    public void schedule(TimerTask task, long delay) {
        add(task, System.currentTimeMillis() + delay, 0);
    }

    public void schedule(TimerTask task, Date time) {
        add(task, time.getTime(), 0);
    }

    public void schedule(TimerTask task, long delay, long period) {
        add(task, System.currentTimeMillis() + delay, period);
    }

    public void scheduleAtFixedRate(TimerTask task, long delay, long period) {
        add(task, System.currentTimeMillis() + delay, period);
    }

    public void cancel() {
        synchronized (tasks) {
            isCanceled = true;
            tasks.clear();
            tasks.notifyAll();
        }
    }

    public int purge() {
        return 0;
    }
}
