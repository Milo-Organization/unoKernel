package uno;

import android.view.Choreographer;
import java.util.ArrayList;
import java.util.List;

/** Tells all animations of a thread when it is time for the next picture. */
public final class Clock implements Choreographer.FrameCallback {
    public interface Listener {
        /** Goes on to a moment in milliseconds. */
        void tick(long now);
    }

    private static final ThreadLocal<Clock> CLOCKS = new ThreadLocal<Clock>() {
        @Override
        protected Clock initialValue() {
            return new Clock();
        }
    };

    private final List<Listener> listeners = new ArrayList<>();
    private boolean isWaiting;

    private Clock() {
    }

    public static Clock mine() {
        return CLOCKS.get();
    }

    public void add(Listener listener) {
        if (!listeners.contains(listener)) {
            listeners.add(listener);
        }
        waitForNext();
    }

    public void remove(Listener listener) {
        listeners.remove(listener);
    }

    private void waitForNext() {
        if (!isWaiting && !listeners.isEmpty()) {
            isWaiting = true;
            Choreographer.getInstance().postFrameCallback(this);
        }
    }

    @Override
    public void doFrame(long time) {
        isWaiting = false;
        for (Listener listener : new ArrayList<>(listeners)) {
            if (listeners.contains(listener)) {
                listener.tick(time / 1000000);
            }
        }
        waitForNext();
    }
}
