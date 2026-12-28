package android.animation;

import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;

/** Keeps its settings, but parts of a layout come and go at once. */
public class LayoutTransition {
    public static final int CHANGE_APPEARING = 0;
    public static final int CHANGE_DISAPPEARING = 1;
    public static final int APPEARING = 2;
    public static final int DISAPPEARING = 3;
    public static final int CHANGING = 4;

    public interface TransitionListener {
        void startTransition(LayoutTransition transition, ViewGroup group, View view, int kind);

        void endTransition(LayoutTransition transition, ViewGroup group, View view, int kind);
    }

    private final List<TransitionListener> listeners = new ArrayList<>();
    private final Animator[] animators = new Animator[5];
    private long duration = 300;

    public void setDuration(long duration) {
        this.duration = duration;
    }

    public void setDuration(int kind, long duration) {
    }

    public long getDuration(int kind) {
        return duration;
    }

    public void setStartDelay(int kind, long delay) {
    }

    public void setStagger(int kind, long time) {
    }

    public void setInterpolator(int kind, TimeInterpolator interpolator) {
    }

    public void setAnimator(int kind, Animator animator) {
        animators[kind] = animator;
    }

    public Animator getAnimator(int kind) {
        return animators[kind];
    }

    public void enableTransitionType(int kind) {
    }

    public void disableTransitionType(int kind) {
    }

    public void setAnimateParentHierarchy(boolean isOn) {
    }

    public boolean isRunning() {
        return false;
    }

    public void addTransitionListener(TransitionListener listener) {
        listeners.add(listener);
    }

    public void removeTransitionListener(TransitionListener listener) {
        listeners.remove(listener);
    }
}
