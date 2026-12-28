package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.util.TypedValue;

public abstract class Animation implements Cloneable {
    public static final int INFINITE = -1;
    public static final int RESTART = 1;
    public static final int REVERSE = 2;
    public static final int START_ON_FIRST_FRAME = -1;
    public static final int ABSOLUTE = 0;
    public static final int RELATIVE_TO_SELF = 1;
    public static final int RELATIVE_TO_PARENT = 2;
    public static final int ZORDER_NORMAL = 0;
    public static final int ZORDER_TOP = 1;
    public static final int ZORDER_BOTTOM = -1;

    public interface AnimationListener {
        void onAnimationStart(Animation animation);

        void onAnimationEnd(Animation animation);

        void onAnimationRepeat(Animation animation);
    }

    /** A place that may be a part of a size. */
    protected static class Description {
        public int type;
        public float value;

        static Description of(TypedValue value) {
            Description result = new Description();
            if (value == null) {
                return result;
            }
            if (value.type == TypedValue.TYPE_FRACTION) {
                result.type = (value.data & 15) == 1 ? RELATIVE_TO_PARENT : RELATIVE_TO_SELF;
                result.value = TypedValue.complexToFloat(value.data);
            } else if (value.type == TypedValue.TYPE_FLOAT) {
                result.value = value.getFloat();
            } else if (value.type == TypedValue.TYPE_DIMENSION) {
                result.value = TypedValue.complexToDimension(value.data, android.content.res.Resources.getSystem()
                        .getDisplayMetrics());
            } else {
                result.value = value.data;
            }
            return result;
        }
    }

    protected boolean mEnded;
    protected boolean mStarted;
    protected boolean mInitialized;
    private long start = START_ON_FIRST_FRAME;
    private long offset;
    private long duration;
    private int repeatCount;
    private int repeatMode = RESTART;
    private int round;
    private boolean fillsBefore = true;
    private boolean fillsAfter;
    private boolean isFillOn;
    private Interpolator interpolator = new AccelerateDecelerateInterpolator();
    private AnimationListener listener;
    private boolean isBackwards;
    private boolean needsMore = true;

    public Animation() {
    }

    public Animation(Context context, AttributeSet attributes) {
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.duration,
            android.R.attr.startOffset, android.R.attr.fillEnabled, android.R.attr.fillBefore,
            android.R.attr.fillAfter, android.R.attr.repeatCount, android.R.attr.repeatMode,
            android.R.attr.interpolator});
        duration = values.getInt(0, 0);
        offset = values.getInt(1, 0);
        isFillOn = values.getBoolean(2, false);
        fillsBefore = values.getBoolean(3, true);
        fillsAfter = values.getBoolean(4, false);
        repeatCount = values.getInt(5, 0);
        repeatMode = values.getInt(6, RESTART);
        int id = values.getResourceId(7, 0);
        if (id != 0) {
            interpolator = AnimationUtils.loadInterpolator(context, id);
        }
        values.recycle();
    }

    @Override
    protected Animation clone() throws CloneNotSupportedException {
        Animation copy = (Animation) super.clone();
        copy.reset();
        return copy;
    }

    public void reset() {
        mInitialized = false;
        mEnded = false;
        mStarted = false;
        round = 0;
        needsMore = true;
        isBackwards = false;
    }

    public void cancel() {
        if (mStarted && !mEnded) {
            mEnded = true;
            tellEnd();
        }
        start = Long.MIN_VALUE;
        needsMore = false;
    }

    public void detach() {
        if (mStarted && !mEnded) {
            mEnded = true;
            tellEnd();
        }
    }

    public boolean isInitialized() {
        return mInitialized;
    }

    public void initialize(int width, int height, int parentWidth, int parentHeight) {
        reset();
        mInitialized = true;
    }

    public void setInterpolator(Context context, int id) {
        setInterpolator(AnimationUtils.loadInterpolator(context, id));
    }

    public void setInterpolator(Interpolator interpolator) {
        this.interpolator = interpolator;
    }

    public Interpolator getInterpolator() {
        return interpolator;
    }

    public void setStartOffset(long offset) {
        this.offset = offset;
    }

    public long getStartOffset() {
        return offset;
    }

    public void setDuration(long duration) {
        this.duration = duration;
    }

    public long getDuration() {
        return duration;
    }

    public void restrictDuration(long most) {
        duration = Math.min(duration, most);
    }

    public void scaleCurrentDuration(float scale) {
        duration = (long) (duration * scale);
    }

    public void setStartTime(long time) {
        start = time;
        mStarted = false;
        mEnded = false;
        isBackwards = false;
        round = 0;
        needsMore = true;
    }

    public long getStartTime() {
        return start;
    }

    public void start() {
        setStartTime(START_ON_FIRST_FRAME);
    }

    public void startNow() {
        setStartTime(AnimationUtils.currentAnimationTimeMillis());
    }

    public void setRepeatMode(int mode) {
        repeatMode = mode;
    }

    public int getRepeatMode() {
        return repeatMode;
    }

    public void setRepeatCount(int count) {
        repeatCount = count < 0 ? INFINITE : count;
    }

    public int getRepeatCount() {
        return repeatCount;
    }

    public void setFillEnabled(boolean isOn) {
        isFillOn = isOn;
    }

    public boolean isFillEnabled() {
        return isFillOn;
    }

    public void setFillBefore(boolean isOn) {
        fillsBefore = isOn;
    }

    public boolean getFillBefore() {
        return fillsBefore;
    }

    public void setFillAfter(boolean isOn) {
        fillsAfter = isOn;
    }

    public boolean getFillAfter() {
        return fillsAfter;
    }

    public void setZAdjustment(int order) {
    }

    public void setDetachWallpaper(boolean isOn) {
    }

    public void setAnimationListener(AnimationListener listener) {
        this.listener = listener;
    }

    public boolean willChangeTransformationMatrix() {
        return true;
    }

    public boolean willChangeBounds() {
        return true;
    }

    public long computeDurationHint() {
        return (offset + duration) * (Math.max(0, repeatCount) + 1);
    }

    protected float getScaleFactor() {
        return 1;
    }

    private void tellEnd() {
        if (listener != null) {
            listener.onAnimationEnd(this);
        }
    }

    public boolean getTransformation(long now, Transformation result, float scale) {
        return getTransformation(now, result);
    }

    /** Works out how it looks at a moment. False if that was the last time. */
    public boolean getTransformation(long now, Transformation result) {
        if (start == START_ON_FIRST_FRAME) {
            start = now;
        }
        float place = duration == 0 ? now < start + offset ? 0 : 1 : (now - start - offset) / (float) duration;
        boolean isOver = place >= 1 || start == Long.MIN_VALUE;
        needsMore = !isOver;
        if (!isFillOn) {
            place = Math.max(0, Math.min(1, place));
        }
        if ((place >= 0 || fillsBefore) && (place <= 1 || fillsAfter)) {
            if (!mStarted) {
                mStarted = true;
                if (listener != null) {
                    listener.onAnimationStart(this);
                }
            }
            place = Math.max(0, Math.min(1, place));
            applyTransformation(interpolator.getInterpolation(isBackwards ? 1 - place : place), result);
        }
        if (isOver) {
            if (repeatCount == round || start == Long.MIN_VALUE) {
                if (!mEnded) {
                    mEnded = true;
                    tellEnd();
                }
            } else {
                round += repeatCount > 0 ? 1 : 0;
                isBackwards ^= repeatMode == REVERSE;
                start = START_ON_FIRST_FRAME;
                needsMore = true;
                if (listener != null) {
                    listener.onAnimationRepeat(this);
                }
            }
        }
        return needsMore;
    }

    public boolean hasStarted() {
        return mStarted;
    }

    public boolean hasEnded() {
        return mEnded;
    }

    protected void applyTransformation(float share, Transformation result) {
    }

    protected float resolveSize(int type, float value, int size, int parentSize) {
        return type == RELATIVE_TO_SELF ? size * value : type == RELATIVE_TO_PARENT ? parentSize * value : value;
    }
}
