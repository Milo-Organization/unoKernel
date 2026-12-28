package android.view;

import android.os.Handler;
import android.os.SystemClock;
import java.util.ArrayList;
import java.util.List;

/** Says when it is time for the next picture. */
public final class Choreographer {
    /** The time between two pictures in milliseconds. */
    private static final long STEP = 16;

    public interface FrameCallback {
        void doFrame(long time);
    }

    private static final ThreadLocal<Choreographer> ALL = new ThreadLocal<Choreographer>() {
        @Override
        protected Choreographer initialValue() {
            return new Choreographer();
        }
    };

    private final Handler handler = new Handler();
    private List<FrameCallback> waiting = new ArrayList<>();
    /** Draws the window after all animations have moved. */
    private Runnable last;
    private boolean isPlanned;
    private long lastFrame;
    private long now;

    private Choreographer() {
    }

    public static Choreographer getInstance() {
        return ALL.get();
    }

    /** The time of the picture that is being made, or 0 between pictures. */
    public static long time() {
        return android.os.Looper.myLooper() == null ? 0 : ALL.get().now;
    }

    private void plan() {
        if (!isPlanned) {
            isPlanned = true;
            handler.postAtTime(this::frame, Math.max(SystemClock.uptimeMillis(), lastFrame + STEP));
        }
    }

    private void frame() {
        isPlanned = false;
        now = SystemClock.uptimeMillis();
        lastFrame = now;
        List<FrameCallback> all = waiting;
        waiting = new ArrayList<>();
        try {
            for (FrameCallback callback : all) {
                callback.doFrame(now * 1000000);
            }
            Runnable draws = last;
            last = null;
            if (draws != null) {
                draws.run();
            }
        } finally {
            now = 0;
        }
    }

    /** Runs something after everything else of the next picture. */
    public void postLast(Runnable what) {
        last = what;
        plan();
    }

    public void postFrameCallback(FrameCallback callback) {
        waiting.add(callback);
        plan();
    }

    public void postFrameCallbackDelayed(FrameCallback callback, long delay) {
        if (delay <= STEP) {
            postFrameCallback(callback);
        } else {
            handler.postDelayed(() -> postFrameCallback(callback), delay - STEP);
        }
    }

    public void removeFrameCallback(FrameCallback callback) {
        while (waiting.remove(callback)) {
            // It may be there more than once.
        }
    }
}

