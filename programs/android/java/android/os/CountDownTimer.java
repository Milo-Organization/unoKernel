package android.os;

public abstract class CountDownTimer {
    private final long total;
    private final long step;
    private long end;
    private boolean isCancelled;
    private final Handler handler = new Handler();
    private final Runnable next = this::go;

    public CountDownTimer(long total, long step) {
        this.total = total;
        this.step = step;
    }

    public final synchronized void cancel() {
        isCancelled = true;
        handler.removeCallbacks(next);
    }

    public final synchronized CountDownTimer start() {
        isCancelled = false;
        end = SystemClock.elapsedRealtime() + total;
        handler.post(next);
        return this;
    }

    private void go() {
        if (isCancelled) {
            return;
        }
        long now = SystemClock.elapsedRealtime();
        long left = end - now;
        if (left <= 0) {
            onFinish();
            return;
        }
        onTick(left);
        long used = SystemClock.elapsedRealtime() - now;
        handler.postDelayed(next, left < step ? Math.max(0, left - used) : Math.max(1, step - used));
    }

    public abstract void onTick(long left);

    public abstract void onFinish();
}
