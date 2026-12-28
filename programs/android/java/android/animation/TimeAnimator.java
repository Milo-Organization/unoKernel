package android.animation;

public class TimeAnimator extends ValueAnimator {
    public interface TimeListener {
        void onTimeUpdate(TimeAnimator animation, long total, long passed);
    }

    private TimeListener listener;
    private long began = -1;
    private long last;

    public TimeAnimator() {
        setFloatValues(0, 1);
        setRepeatCount(INFINITE);
    }

    public void setTimeListener(TimeListener listener) {
        this.listener = listener;
    }

    @Override
    public void start() {
        began = -1;
        super.start();
    }

    @Override
    public void tick(long now) {
        super.tick(now);
        if (began < 0) {
            began = now;
            last = now;
        }
        if (listener != null && isStarted()) {
            listener.onTimeUpdate(this, now - began, now - last);
        }
        last = now;
    }
}
