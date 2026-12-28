package android.view;

import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.animation.TimeInterpolator;
import android.animation.ValueAnimator;
import android.util.Property;
import java.util.LinkedHashMap;
import java.util.Map;

/** Moves and fades a view in short calls: `view.animate().alpha(0)`. */
public class ViewPropertyAnimator {
    private final View view;
    private final Map<Property<View, Float>, Float> wanted = new LinkedHashMap<>();
    private final Map<Property<View, Float>, ValueAnimator> running = new LinkedHashMap<>();
    private long duration = -1;
    private long delay;
    private TimeInterpolator interpolator;
    private Animator.AnimatorListener listener;
    private ValueAnimator.AnimatorUpdateListener updates;
    private Runnable first;
    private Runnable last;
    private final Runnable starter = this::begin;

    ViewPropertyAnimator(View view) {
        this.view = view;
    }

    public ViewPropertyAnimator setDuration(long duration) {
        this.duration = duration;
        return this;
    }

    public long getDuration() {
        return duration < 0 ? 300 : duration;
    }

    public ViewPropertyAnimator setStartDelay(long delay) {
        this.delay = delay;
        return this;
    }

    public long getStartDelay() {
        return delay;
    }

    public ViewPropertyAnimator setInterpolator(TimeInterpolator interpolator) {
        this.interpolator = interpolator;
        return this;
    }

    public TimeInterpolator getInterpolator() {
        return interpolator;
    }

    public ViewPropertyAnimator setListener(Animator.AnimatorListener listener) {
        this.listener = listener;
        return this;
    }

    public ViewPropertyAnimator setUpdateListener(ValueAnimator.AnimatorUpdateListener listener) {
        updates = listener;
        return this;
    }

    public ViewPropertyAnimator withStartAction(Runnable action) {
        first = action;
        return this;
    }

    public ViewPropertyAnimator withEndAction(Runnable action) {
        last = action;
        return this;
    }

    public ViewPropertyAnimator withLayer() {
        return this;
    }

    private ViewPropertyAnimator to(Property<View, Float> property, float value) {
        ValueAnimator old = running.remove(property);
        if (old != null && running.values().stream().noneMatch(each -> each == old)) {
            old.cancel();
        }
        wanted.put(property, value);
        view.removeCallbacks(starter);
        view.postOnAnimation(starter);
        return this;
    }

    private ViewPropertyAnimator by(Property<View, Float> property, float value) {
        Float before = wanted.get(property);
        return to(property, (before == null ? property.get(view) : before) + value);
    }

    public ViewPropertyAnimator x(float value) {
        return to(View.X, value);
    }

    public ViewPropertyAnimator xBy(float value) {
        return by(View.X, value);
    }

    public ViewPropertyAnimator y(float value) {
        return to(View.Y, value);
    }

    public ViewPropertyAnimator yBy(float value) {
        return by(View.Y, value);
    }

    public ViewPropertyAnimator z(float value) {
        return to(View.Z, value);
    }

    public ViewPropertyAnimator zBy(float value) {
        return by(View.Z, value);
    }

    public ViewPropertyAnimator rotation(float value) {
        return to(View.ROTATION, value);
    }

    public ViewPropertyAnimator rotationBy(float value) {
        return by(View.ROTATION, value);
    }

    public ViewPropertyAnimator rotationX(float value) {
        return to(View.ROTATION_X, value);
    }

    public ViewPropertyAnimator rotationXBy(float value) {
        return by(View.ROTATION_X, value);
    }

    public ViewPropertyAnimator rotationY(float value) {
        return to(View.ROTATION_Y, value);
    }

    public ViewPropertyAnimator rotationYBy(float value) {
        return by(View.ROTATION_Y, value);
    }

    public ViewPropertyAnimator translationX(float value) {
        return to(View.TRANSLATION_X, value);
    }

    public ViewPropertyAnimator translationXBy(float value) {
        return by(View.TRANSLATION_X, value);
    }

    public ViewPropertyAnimator translationY(float value) {
        return to(View.TRANSLATION_Y, value);
    }

    public ViewPropertyAnimator translationYBy(float value) {
        return by(View.TRANSLATION_Y, value);
    }

    public ViewPropertyAnimator translationZ(float value) {
        return to(View.TRANSLATION_Z, value);
    }

    public ViewPropertyAnimator translationZBy(float value) {
        return by(View.TRANSLATION_Z, value);
    }

    public ViewPropertyAnimator scaleX(float value) {
        return to(View.SCALE_X, value);
    }

    public ViewPropertyAnimator scaleXBy(float value) {
        return by(View.SCALE_X, value);
    }

    public ViewPropertyAnimator scaleY(float value) {
        return to(View.SCALE_Y, value);
    }

    public ViewPropertyAnimator scaleYBy(float value) {
        return by(View.SCALE_Y, value);
    }

    public ViewPropertyAnimator alpha(float value) {
        return to(View.ALPHA, value);
    }

    public ViewPropertyAnimator alphaBy(float value) {
        return by(View.ALPHA, value);
    }

    public void start() {
        view.removeCallbacks(starter);
        begin();
    }

    public void cancel() {
        view.removeCallbacks(starter);
        wanted.clear();
        for (ValueAnimator animator : new java.util.HashSet<>(running.values())) {
            animator.cancel();
        }
        running.clear();
    }

    private void begin() {
        Runnable before = first;
        Runnable after = last;
        first = null;
        last = null;
        Map<Property<View, Float>, float[]> ways = new LinkedHashMap<>();
        for (Map.Entry<Property<View, Float>, Float> each : wanted.entrySet()) {
            ways.put(each.getKey(), new float[] {each.getKey().get(view), each.getValue()});
        }
        wanted.clear();
        ValueAnimator animator = ValueAnimator.ofFloat(0, 1);
        animator.setDuration(getDuration());
        animator.setStartDelay(delay);
        if (interpolator != null) {
            animator.setInterpolator(interpolator);
        }
        for (Property<View, Float> property : ways.keySet()) {
            running.put(property, animator);
        }
        animator.addUpdateListener(now -> {
            float share = now.getAnimatedFraction();
            for (Map.Entry<Property<View, Float>, float[]> each : ways.entrySet()) {
                if (running.get(each.getKey()) == animator) {
                    float[] way = each.getValue();
                    each.getKey().set(view, way[0] + (way[1] - way[0]) * share);
                }
            }
        });
        if (updates != null) {
            animator.addUpdateListener(updates);
        }
        animator.addListener(new AnimatorListenerAdapter() {
            private boolean isCancelled;

            @Override
            public void onAnimationStart(Animator animation) {
                if (before != null) {
                    before.run();
                }
            }

            @Override
            public void onAnimationCancel(Animator animation) {
                isCancelled = true;
            }

            @Override
            public void onAnimationEnd(Animator animation) {
                running.values().removeIf(each -> each == animator);
                if (after != null && !isCancelled) {
                    after.run();
                }
            }
        });
        if (listener != null) {
            animator.addListener(listener);
        }
        animator.start();
    }
}
