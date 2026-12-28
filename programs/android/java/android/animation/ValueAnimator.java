package android.animation;

import android.os.Looper;
import android.util.AndroidRuntimeException;
import android.view.animation.AccelerateDecelerateInterpolator;
import android.view.animation.AnimationUtils;
import android.view.animation.LinearInterpolator;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Map;

public class ValueAnimator extends Animator implements uno.Clock.Listener {
    public static final int RESTART = 1;
    public static final int REVERSE = 2;
    public static final int INFINITE = -1;

    public interface AnimatorUpdateListener {
        void onAnimationUpdate(ValueAnimator animation);
    }

    private static final TimeInterpolator USUAL = new AccelerateDecelerateInterpolator();
    private static float speed = 1;

    PropertyValuesHolder[] values = new PropertyValuesHolder[0];
    private Map<String, PropertyValuesHolder> names = new HashMap<>();
    private ArrayList<AnimatorUpdateListener> updateListeners = new ArrayList<>();
    private TimeInterpolator interpolator = USUAL;
    private long duration = 300;
    private long delay;
    private int repeatCount;
    private int repeatMode = RESTART;
    /** When it began, without the delay. Below zero if it does not run. */
    private long start = -1;
    private long pausedAt;
    private boolean isStarted;
    private boolean isRunning;
    private boolean isBackwards;
    private boolean isReady;
    private int round;
    private float share;
    private float seek = -1;
    private uno.Clock clock;

    public ValueAnimator() {
    }

    public static ValueAnimator ofInt(int... values) {
        ValueAnimator animator = new ValueAnimator();
        animator.setIntValues(values);
        return animator;
    }

    public static ValueAnimator ofArgb(int... values) {
        ValueAnimator animator = ofInt(values);
        animator.setEvaluator(new ArgbEvaluator());
        return animator;
    }

    public static ValueAnimator ofFloat(float... values) {
        ValueAnimator animator = new ValueAnimator();
        animator.setFloatValues(values);
        return animator;
    }

    public static ValueAnimator ofPropertyValuesHolder(PropertyValuesHolder... values) {
        ValueAnimator animator = new ValueAnimator();
        animator.setValues(values);
        return animator;
    }

    public static ValueAnimator ofObject(TypeEvaluator evaluator, Object... values) {
        ValueAnimator animator = new ValueAnimator();
        animator.setObjectValues(values);
        animator.setEvaluator(evaluator);
        return animator;
    }

    public static float getDurationScale() {
        return speed;
    }

    public static boolean areAnimatorsEnabled() {
        return speed != 0;
    }

    public static long getFrameDelay() {
        return 10;
    }

    public static void setFrameDelay(long delay) {
    }

    public void setIntValues(int... values) {
        if (this.values.length == 0) {
            setValues(PropertyValuesHolder.ofInt("", values));
        } else {
            this.values[0].setIntValues(values);
        }
        isReady = false;
    }

    public void setFloatValues(float... values) {
        if (this.values.length == 0) {
            setValues(PropertyValuesHolder.ofFloat("", values));
        } else {
            this.values[0].setFloatValues(values);
        }
        isReady = false;
    }

    public void setObjectValues(Object... values) {
        if (this.values.length == 0) {
            setValues(PropertyValuesHolder.ofObject("", null, values));
        } else {
            this.values[0].setObjectValues(values);
        }
        isReady = false;
    }

    public void setValues(PropertyValuesHolder... values) {
        this.values = values;
        names.clear();
        for (PropertyValuesHolder value : values) {
            names.put(value.getPropertyName(), value);
        }
        isReady = false;
    }

    public PropertyValuesHolder[] getValues() {
        return values;
    }

    public void setEvaluator(TypeEvaluator evaluator) {
        if (evaluator != null && values.length > 0) {
            values[0].setEvaluator(evaluator);
        }
    }

    /** Reads what is still missing before it starts. */
    void initAnimation() {
        isReady = true;
    }

    private void prepare() {
        if (!isReady) {
            initAnimation();
            isReady = true;
        }
    }

    @Override
    public ValueAnimator setDuration(long duration) {
        if (duration < 0) {
            throw new IllegalArgumentException("Animators cannot have negative duration: " + duration);
        }
        this.duration = duration;
        return this;
    }

    @Override
    public long getDuration() {
        return duration;
    }

    @Override
    public long getTotalDuration() {
        return repeatCount == INFINITE ? DURATION_INFINITE : delay + duration * (repeatCount + 1);
    }

    @Override
    public long getStartDelay() {
        return delay;
    }

    @Override
    public void setStartDelay(long delay) {
        this.delay = Math.max(0, delay);
    }

    public void setRepeatCount(int count) {
        repeatCount = count;
    }

    public int getRepeatCount() {
        return repeatCount;
    }

    public void setRepeatMode(int mode) {
        repeatMode = mode;
    }

    public int getRepeatMode() {
        return repeatMode;
    }

    @Override
    public void setInterpolator(TimeInterpolator interpolator) {
        this.interpolator = interpolator == null ? new LinearInterpolator() : interpolator;
    }

    @Override
    public TimeInterpolator getInterpolator() {
        return interpolator;
    }

    public void addUpdateListener(AnimatorUpdateListener listener) {
        updateListeners.add(listener);
    }

    public void removeUpdateListener(AnimatorUpdateListener listener) {
        updateListeners.remove(listener);
    }

    public void removeAllUpdateListeners() {
        updateListeners.clear();
    }

    public Object getAnimatedValue() {
        return values.length == 0 ? null : values[0].value();
    }

    public Object getAnimatedValue(String name) {
        PropertyValuesHolder value = names.get(name);
        return value == null ? null : value.value();
    }

    public float getAnimatedFraction() {
        return share;
    }

    public long getCurrentPlayTime() {
        return !isStarted || start < 0 ? 0 : Math.max(0, now() - start);
    }

    public void setCurrentPlayTime(long time) {
        setCurrentFraction(duration == 0 ? 1 : time / (float) duration);
    }

    public void setCurrentFraction(float fraction) {
        prepare();
        if (isStarted) {
            start = now() - (long) (fraction * duration);
        } else {
            seek = fraction;
        }
        animate(fraction);
    }

    private static long now() {
        return AnimationUtils.currentAnimationTimeMillis();
    }

    private void begin(boolean backwards) {
        if (Looper.myLooper() == null) {
            throw new AndroidRuntimeException("Animators may only be run on Looper threads");
        }
        isBackwards = backwards;
        isStarted = true;
        isRunning = false;
        isPaused = false;
        round = 0;
        start = now() + delay;
        if (seek > 0) {
            start -= (long) (seek * duration);
        }
        seek = -1;
        clock = uno.Clock.mine();
        clock.add(this);
        if (delay == 0) {
            run();
            animate(duration == 0 ? 1 : (now() - start) / (float) duration);
        }
    }

    private void run() {
        prepare();
        isRunning = true;
        tellStart(isBackwards);
    }

    @Override
    public void start() {
        begin(false);
    }

    @Override
    public void reverse() {
        if (isRunning) {
            long now = now();
            long played = now - start;
            start = now - Math.max(0, duration - played);
            isBackwards = !isBackwards;
        } else {
            begin(true);
        }
    }

    @Override
    public void tick(long now) {
        if (isPaused || start > now) {
            return;
        }
        if (!isRunning) {
            run();
        }
        float place = duration == 0 ? 1 : (now - start) / (float) duration;
        boolean isOver = repeatCount != INFINITE && place >= repeatCount + 1;
        if (duration == 0 && repeatCount == INFINITE) {
            isOver = true;
        }
        int nextRound = (int) place;
        if (!isOver && nextRound > round) {
            round = nextRound;
            for (AnimatorListener listener : new ArrayList<>(listeners)) {
                listener.onAnimationRepeat(this);
            }
        }
        animate(isOver ? repeatCount == INFINITE ? 1 : repeatCount + 1 : place);
        if (isOver) {
            finish();
        }
    }

    /** Shows it at a place, where every whole number is another round. */
    private void animate(float place) {
        float most = repeatCount == INFINITE ? Float.MAX_VALUE : repeatCount + 1;
        place = Math.max(0, Math.min(place, most));
        int count = (int) place;
        float inside = place - count;
        if (inside == 0 && count > 0 && place == most) {
            count--;
            inside = 1;
        }
        boolean turnsBack = repeatMode == REVERSE && (count & 1) == 1;
        animateValue(turnsBack != isBackwards ? 1 - inside : inside);
    }

    void animateValue(float place) {
        share = interpolator.getInterpolation(place);
        for (PropertyValuesHolder value : values) {
            value.move(share);
        }
        for (AnimatorUpdateListener listener : new ArrayList<>(updateListeners)) {
            listener.onAnimationUpdate(this);
        }
    }

    private void finish() {
        if (!isStarted) {
            return;
        }
        isStarted = false;
        clock.remove(this);
        boolean wasRunning = isRunning;
        isRunning = false;
        isPaused = false;
        if (wasRunning) {
            tellEnd(isBackwards);
        }
        isBackwards = false;
    }

    @Override
    public void cancel() {
        if (isStarted) {
            if (!isRunning) {
                isRunning = true;
                tellStart(isBackwards);
            }
            tellCancel();
            finish();
        }
    }

    @Override
    public void end() {
        if (!isStarted) {
            begin(false);
        }
        if (!isRunning) {
            run();
        }
        animate(repeatCount == INFINITE ? 1 : repeatCount + 1);
        finish();
    }

    @Override
    public void pause() {
        boolean wasPaused = isPaused;
        super.pause();
        if (isPaused && !wasPaused) {
            pausedAt = now();
        }
    }

    @Override
    public void resume() {
        if (isPaused) {
            start += now() - pausedAt;
        }
        super.resume();
    }

    @Override
    public boolean isRunning() {
        return isRunning;
    }

    @Override
    public boolean isStarted() {
        return isStarted;
    }

    @Override
    public ValueAnimator clone() {
        ValueAnimator copy = (ValueAnimator) super.clone();
        copy.updateListeners = new ArrayList<>(updateListeners);
        copy.isStarted = false;
        copy.isRunning = false;
        copy.isReady = false;
        copy.start = -1;
        copy.names = new HashMap<>();
        PropertyValuesHolder[] all = new PropertyValuesHolder[values.length];
        for (int i = 0; i < all.length; i++) {
            all[i] = values[i].clone();
        }
        copy.setValues(all);
        return copy;
    }
}
