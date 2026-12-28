package android.animation;

import java.util.ArrayList;

public abstract class Animator implements Cloneable {
    public static final long DURATION_INFINITE = -1;

    public interface AnimatorListener {
        default void onAnimationStart(Animator animation, boolean isReverse) {
            onAnimationStart(animation);
        }

        default void onAnimationEnd(Animator animation, boolean isReverse) {
            onAnimationEnd(animation);
        }

        void onAnimationStart(Animator animation);

        void onAnimationEnd(Animator animation);

        void onAnimationCancel(Animator animation);

        void onAnimationRepeat(Animator animation);
    }

    public interface AnimatorPauseListener {
        void onAnimationPause(Animator animation);

        void onAnimationResume(Animator animation);
    }

    ArrayList<AnimatorListener> listeners = new ArrayList<>();
    ArrayList<AnimatorPauseListener> pauseListeners = new ArrayList<>();
    boolean isPaused;

    public void start() {
    }

    public void cancel() {
    }

    public void end() {
    }

    public void pause() {
        if (isStarted() && !isPaused) {
            isPaused = true;
            for (AnimatorPauseListener listener : new ArrayList<>(pauseListeners)) {
                listener.onAnimationPause(this);
            }
        }
    }

    public void resume() {
        if (isPaused) {
            isPaused = false;
            for (AnimatorPauseListener listener : new ArrayList<>(pauseListeners)) {
                listener.onAnimationResume(this);
            }
        }
    }

    public boolean isPaused() {
        return isPaused;
    }

    public abstract long getStartDelay();

    public abstract void setStartDelay(long delay);

    public abstract Animator setDuration(long duration);

    public abstract long getDuration();

    public long getTotalDuration() {
        long duration = getDuration();
        return duration == DURATION_INFINITE ? DURATION_INFINITE : getStartDelay() + duration;
    }

    public abstract void setInterpolator(TimeInterpolator interpolator);

    public TimeInterpolator getInterpolator() {
        return null;
    }

    public abstract boolean isRunning();

    public boolean isStarted() {
        return isRunning();
    }

    public void addListener(AnimatorListener listener) {
        listeners.add(listener);
    }

    public void removeListener(AnimatorListener listener) {
        listeners.remove(listener);
    }

    public ArrayList<AnimatorListener> getListeners() {
        return listeners.isEmpty() ? null : listeners;
    }

    public void addPauseListener(AnimatorPauseListener listener) {
        pauseListeners.add(listener);
    }

    public void removePauseListener(AnimatorPauseListener listener) {
        pauseListeners.remove(listener);
    }

    public void removeAllListeners() {
        listeners.clear();
        pauseListeners.clear();
    }

    public void setupStartValues() {
    }

    public void setupEndValues() {
    }

    public void setTarget(Object target) {
    }

    void reverse() {
    }

    void tellStart(boolean isReverse) {
        for (AnimatorListener listener : new ArrayList<>(listeners)) {
            listener.onAnimationStart(this, isReverse);
        }
    }

    void tellEnd(boolean isReverse) {
        for (AnimatorListener listener : new ArrayList<>(listeners)) {
            listener.onAnimationEnd(this, isReverse);
        }
    }

    void tellCancel() {
        for (AnimatorListener listener : new ArrayList<>(listeners)) {
            listener.onAnimationCancel(this);
        }
    }

    @Override
    public Animator clone() {
        try {
            Animator copy = (Animator) super.clone();
            copy.listeners = new ArrayList<>(listeners);
            copy.pauseListeners = new ArrayList<>(pauseListeners);
            return copy;
        } catch (CloneNotSupportedException error) {
            throw new AssertionError(error);
        }
    }
}
