package android.widget;

import android.animation.ValueAnimator;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.graphics.PorterDuff;
import android.graphics.drawable.Animatable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.LayerDrawable;
import android.os.Looper;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.view.View;
import android.view.animation.AnimationUtils;
import android.view.animation.Interpolator;
import android.view.animation.LinearInterpolator;

/** Shows how far something is, or that it is not known how long it takes. */
public class ProgressBar extends View {
    private static final int FULL = 10000;

    /** What stays when the screen is built anew. */
    static class SavedState extends BaseSavedState {
        int progress;
        int secondary;

        SavedState(Parcelable above) {
            super(above);
        }
    }

    int leastWide = 24;
    int mostWide = 48;
    int leastHigh = 24;
    int mostHigh = 48;
    private int progress;
    private int secondary;
    private int least;
    private int most = 100;
    private boolean isIndeterminate;
    private boolean onlyIndeterminate;
    private Drawable known;
    private Drawable unknown;
    private Drawable shown;
    private final ColorStateList[] tints = new ColorStateList[4];
    private final PorterDuff.Mode[] modes = new PorterDuff.Mode[4];
    private Interpolator interpolator = new LinearInterpolator();
    private ValueAnimator runner;
    private ValueAnimator mover;
    private float shownPart;
    private boolean isRunning;
    private boolean isReady;

    public ProgressBar(Context context) {
        this(context, null);
    }

    public ProgressBar(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.progressBarStyle);
    }

    public ProgressBar(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ProgressBar(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.max,
            android.R.attr.min, android.R.attr.progress, android.R.attr.secondaryProgress,
            android.R.attr.indeterminate, android.R.attr.indeterminateOnly, android.R.attr.indeterminateDrawable,
            android.R.attr.progressDrawable, android.R.attr.minWidth, android.R.attr.maxWidth,
            android.R.attr.minHeight, android.R.attr.maxHeight, android.R.attr.progressTint,
            android.R.attr.secondaryProgressTint, android.R.attr.progressBackgroundTint,
            android.R.attr.indeterminateTint}, fromTheme, style);
        leastWide = values.getDimensionPixelSize(8, leastWide);
        mostWide = values.getDimensionPixelSize(9, mostWide);
        leastHigh = values.getDimensionPixelSize(10, leastHigh);
        mostHigh = values.getDimensionPixelSize(11, mostHigh);
        for (int i = 0; i < 4; i++) {
            if (values.hasValue(12 + i)) {
                tints[i] = values.getColorStateList(12 + i);
            }
        }
        setProgressDrawable(values.getDrawable(7));
        setIndeterminateDrawable(values.getDrawable(6));
        least = values.getInt(1, 0);
        most = Math.max(least, values.getInt(0, 100));
        progress = clamp(values.getInt(2, least));
        secondary = clamp(values.getInt(3, least));
        onlyIndeterminate = values.getBoolean(5, false);
        isReady = true;
        setIndeterminate(onlyIndeterminate || values.getBoolean(4, false));
        values.recycle();
        shownPart = part(progress);
        shown = isIndeterminate ? unknown : known;
        refresh();
    }

    private int clamp(int value) {
        return Math.max(least, Math.min(value, most));
    }

    private float part(int value) {
        return most == least ? 0 : (float) (value - least) / (most - least);
    }

    private void onMainThread(Runnable what) {
        if (Looper.myLooper() == Looper.getMainLooper()) {
            what.run();
        } else {
            post(what);
        }
    }

    // ---- The numbers ----

    public synchronized int getProgress() {
        return isIndeterminate ? 0 : progress;
    }

    public synchronized void setProgress(int value) {
        change(value, false, false);
    }

    public void setProgress(int value, boolean isSmooth) {
        change(value, isSmooth, false);
    }

    /** Changes the progress. Returns whether it is another one now. */
    boolean change(int value, boolean isSmooth, boolean byUser) {
        if (isIndeterminate) {
            return false;
        }
        int next = clamp(value);
        if (next == progress) {
            return false;
        }
        progress = next;
        onMainThread(() -> {
            if (isSmooth && isAttachedToWindow()) {
                if (mover != null) {
                    mover.cancel();
                }
                mover = ValueAnimator.ofFloat(shownPart, part(progress));
                mover.setDuration(80);
                mover.addUpdateListener(animation -> {
                    shownPart = (Float) animation.getAnimatedValue();
                    refresh();
                });
                mover.start();
            } else {
                shownPart = part(progress);
                refresh();
            }
            onProgress(byUser);
        });
        return true;
    }

    void onProgress(boolean byUser) {
    }

    /** How far the bar is drawn, from 0 to 1. */
    float shownPart() {
        return shownPart;
    }

    public synchronized int getSecondaryProgress() {
        return isIndeterminate ? 0 : secondary;
    }

    public synchronized void setSecondaryProgress(int value) {
        if (!isIndeterminate && clamp(value) != secondary) {
            secondary = clamp(value);
            onMainThread(this::refresh);
        }
    }

    public synchronized int getMax() {
        return most;
    }

    public synchronized void setMax(int value) {
        if (most != Math.max(least, value)) {
            most = Math.max(least, value);
            limitsChanged();
        }
    }

    public synchronized int getMin() {
        return least;
    }

    public synchronized void setMin(int value) {
        if (least != Math.min(most, value)) {
            least = Math.min(most, value);
            limitsChanged();
        }
    }

    private void limitsChanged() {
        progress = clamp(progress);
        secondary = clamp(secondary);
        shownPart = part(progress);
        onMainThread(this::refresh);
    }

    public final synchronized void incrementProgressBy(int more) {
        setProgress(progress + more);
    }

    public final synchronized void incrementSecondaryProgressBy(int more) {
        setSecondaryProgress(secondary + more);
    }

    // ---- Pictures ----

    private Drawable layer(int id) {
        return known instanceof LayerDrawable ? ((LayerDrawable) known).findDrawableByLayerId(id) : null;
    }

    /** Gives the pictures the lengths that fit the numbers. */
    private void refresh() {
        if (known != null) {
            Drawable first = layer(android.R.id.progress);
            if (first != null) {
                first.setLevel((int) (shownPart * FULL));
                Drawable second = layer(android.R.id.secondaryProgress);
                if (second != null) {
                    second.setLevel((int) (part(secondary) * FULL));
                }
            } else {
                known.setLevel((int) (shownPart * FULL));
            }
        }
        invalidate();
    }

    private void tint(Drawable drawable, int which) {
        if (drawable != null && tints[which] != null) {
            drawable.mutate().setTintList(tints[which]);
            if (modes[which] != null) {
                drawable.setTintMode(modes[which]);
            }
            drawable.setState(getDrawableState());
        }
    }

    private void tintAll() {
        if (known != null) {
            Drawable first = layer(android.R.id.progress);
            tint(first != null ? first : known, 0);
            tint(layer(android.R.id.secondaryProgress), 1);
            tint(layer(android.R.id.background), 2);
        }
        tint(unknown, 3);
        invalidate();
    }

    private Drawable use(Drawable old, Drawable next) {
        if (old != null) {
            old.setCallback(null);
            unscheduleDrawable(old);
        }
        if (next != null) {
            next.setCallback(this);
            next.setLayoutDirection(getLayoutDirection());
            if (next.isStateful()) {
                next.setState(getDrawableState());
            }
        }
        return next;
    }

    public void setProgressDrawable(Drawable drawable) {
        if (known == drawable) {
            return;
        }
        boolean isShown = shown == known;
        known = use(known, drawable);
        if (drawable != null && drawable.getMinimumHeight() > mostHigh) {
            mostHigh = drawable.getMinimumHeight();
        }
        shown = isShown ? known : shown;
        tintAll();
        place(getWidth(), getHeight());
        refresh();
        requestLayout();
    }

    public void setProgressDrawableTiled(Drawable drawable) {
        setProgressDrawable(drawable);
    }

    public Drawable getProgressDrawable() {
        return known;
    }

    public void setIndeterminateDrawable(Drawable drawable) {
        if (unknown == drawable) {
            return;
        }
        boolean isShown = shown == unknown && unknown != null;
        stop();
        unknown = use(unknown, drawable);
        shown = isShown ? unknown : shown;
        tintAll();
        place(getWidth(), getHeight());
        run();
    }

    public void setIndeterminateDrawableTiled(Drawable drawable) {
        setIndeterminateDrawable(drawable);
    }

    public Drawable getIndeterminateDrawable() {
        return unknown;
    }

    public Drawable getCurrentDrawable() {
        return shown;
    }

    private void setTint(int which, ColorStateList tint) {
        tints[which] = tint;
        tintAll();
    }

    private void setMode(int which, PorterDuff.Mode mode) {
        modes[which] = mode;
        tintAll();
    }

    public void setProgressTintList(ColorStateList tint) {
        setTint(0, tint);
    }

    public ColorStateList getProgressTintList() {
        return tints[0];
    }

    public void setProgressTintMode(PorterDuff.Mode mode) {
        setMode(0, mode);
    }

    public PorterDuff.Mode getProgressTintMode() {
        return modes[0];
    }

    public void setProgressTintBlendMode(BlendMode mode) {
    }

    public void setSecondaryProgressTintList(ColorStateList tint) {
        setTint(1, tint);
    }

    public ColorStateList getSecondaryProgressTintList() {
        return tints[1];
    }

    public void setSecondaryProgressTintMode(PorterDuff.Mode mode) {
        setMode(1, mode);
    }

    public PorterDuff.Mode getSecondaryProgressTintMode() {
        return modes[1];
    }

    public void setProgressBackgroundTintList(ColorStateList tint) {
        setTint(2, tint);
    }

    public ColorStateList getProgressBackgroundTintList() {
        return tints[2];
    }

    public void setProgressBackgroundTintMode(PorterDuff.Mode mode) {
        setMode(2, mode);
    }

    public PorterDuff.Mode getProgressBackgroundTintMode() {
        return modes[2];
    }

    public void setIndeterminateTintList(ColorStateList tint) {
        setTint(3, tint);
    }

    public ColorStateList getIndeterminateTintList() {
        return tints[3];
    }

    public void setIndeterminateTintMode(PorterDuff.Mode mode) {
        setMode(3, mode);
    }

    public PorterDuff.Mode getIndeterminateTintMode() {
        return modes[3];
    }

    // ---- Moving while the time is not known ----

    public synchronized boolean isIndeterminate() {
        return isIndeterminate;
    }

    public synchronized void setIndeterminate(boolean isOn) {
        if (!isReady || (!onlyIndeterminate || !isIndeterminate) && isOn != isIndeterminate) {
            isIndeterminate = isOn;
            shown = isOn ? unknown : known;
            place(getWidth(), getHeight());
            if (isOn) {
                run();
            } else {
                stop();
            }
            invalidate();
        }
    }

    public boolean isAnimating() {
        return isRunning;
    }

    private void run() {
        if (!isIndeterminate || isRunning || unknown == null || !isAttachedToWindow() || !isShown()) {
            return;
        }
        isRunning = true;
        if (unknown instanceof Animatable) {
            ((Animatable) unknown).start();
            return;
        }
        // A bar has no picture that moves on its own, so a short piece runs along it.
        runner = ValueAnimator.ofFloat(0, 1);
        runner.setDuration(1400);
        runner.setRepeatCount(ValueAnimator.INFINITE);
        runner.setInterpolator(interpolator);
        runner.addUpdateListener(animation -> invalidate());
        runner.start();
    }

    private void stop() {
        if (!isRunning) {
            return;
        }
        isRunning = false;
        if (unknown instanceof Animatable) {
            ((Animatable) unknown).stop();
        }
        if (runner != null) {
            runner.cancel();
            runner = null;
        }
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

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        run();
    }

    @Override
    protected void onDetachedFromWindow() {
        stop();
        super.onDetachedFromWindow();
    }

    @Override
    public void onVisibilityAggregated(boolean isVisible) {
        super.onVisibilityAggregated(isVisible);
        if (isVisible) {
            run();
        } else {
            stop();
        }
    }

    // ---- Size and drawing ----

    public void setMinWidth(int width) {
        leastWide = width;
        requestLayout();
    }

    public int getMinWidth() {
        return leastWide;
    }

    public void setMaxWidth(int width) {
        mostWide = width;
        requestLayout();
    }

    public int getMaxWidth() {
        return mostWide;
    }

    public void setMinHeight(int height) {
        leastHigh = height;
        requestLayout();
    }

    public int getMinHeight() {
        return leastHigh;
    }

    public void setMaxHeight(int height) {
        mostHigh = height;
        requestLayout();
    }

    public int getMaxHeight() {
        return mostHigh;
    }

    @Override
    protected synchronized void onMeasure(int widthSpec, int heightSpec) {
        int width = 0;
        int height = 0;
        if (shown != null) {
            width = Math.max(leastWide, Math.min(mostWide, shown.getIntrinsicWidth()));
            height = Math.max(leastHigh, Math.min(mostHigh, shown.getIntrinsicHeight()));
        }
        setMeasuredDimension(resolveSizeAndState(width + getPaddingLeft() + getPaddingRight(), widthSpec, 0),
                resolveSizeAndState(height + getPaddingTop() + getPaddingBottom(), heightSpec, 0));
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        place(width, height);
    }

    private void place(int width, int height) {
        int innerWidth = width - getPaddingLeft() - getPaddingRight();
        int innerHeight = height - getPaddingTop() - getPaddingBottom();
        if (innerWidth <= 0 || innerHeight <= 0) {
            return;
        }
        if (known != null) {
            known.setBounds(0, 0, innerWidth, innerHeight);
        }
        if (unknown != null) {
            int left = 0;
            int top = 0;
            int right = innerWidth;
            int bottom = innerHeight;
            int wide = unknown.getIntrinsicWidth();
            int high = unknown.getIntrinsicHeight();
            if (onlyIndeterminate && wide > 0 && high > 0) {
                // A circle stays a circle.
                float scale = Math.min((float) innerWidth / wide, (float) innerHeight / high);
                int w = Math.round(wide * scale);
                int h = Math.round(high * scale);
                left = (innerWidth - w) / 2;
                top = (innerHeight - h) / 2;
                right = left + w;
                bottom = top + h;
            }
            unknown.setBounds(left, top, right, bottom);
        }
    }

    boolean isTurned() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL;
    }

    @Override
    protected synchronized void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (shown == null) {
            return;
        }
        canvas.save();
        if (isTurned()) {
            canvas.translate(getWidth() - getPaddingRight(), getPaddingTop());
            canvas.scale(-1, 1);
        } else {
            canvas.translate(getPaddingLeft(), getPaddingTop());
        }
        if (runner != null && isIndeterminate) {
            drawRunning(canvas);
        } else {
            shown.draw(canvas);
        }
        canvas.restore();
    }

    private void drawRunning(Canvas canvas) {
        int width = getWidth() - getPaddingLeft() - getPaddingRight();
        int height = getHeight() - getPaddingTop() - getPaddingBottom();
        shown.setLevel(0);
        Drawable moving = shown instanceof LayerDrawable ? ((LayerDrawable) shown).findDrawableByLayerId(
                android.R.id.progress) : null;
        if (moving == null) {
            shown.draw(canvas);
            return;
        }
        moving.setLevel(0);
        shown.draw(canvas);
        float time = (Float) runner.getAnimatedValue();
        float start = Math.max(0, time * 1.4f - 0.4f);
        float end = Math.min(1, time * 1.4f);
        canvas.clipRect(start * width, 0, end * width, height);
        moving.setLevel(FULL);
        moving.draw(canvas);
        moving.setLevel(0);
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable != null && (drawable == known || drawable == unknown) || super.verifyDrawable(drawable);
    }

    @Override
    public void invalidateDrawable(Drawable drawable) {
        if (verifyDrawable(drawable)) {
            invalidate();
        } else {
            super.invalidateDrawable(drawable);
        }
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        int[] state = getDrawableState();
        boolean isChanged = known != null && known.isStateful() && known.setState(state);
        isChanged |= unknown != null && unknown.isStateful() && unknown.setState(state);
        if (isChanged) {
            invalidate();
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (known != null) {
            known.jumpToCurrentState();
        }
        if (unknown != null) {
            unknown.jumpToCurrentState();
        }
    }

    @Override
    public Parcelable onSaveInstanceState() {
        SavedState state = new SavedState(super.onSaveInstanceState());
        state.progress = progress;
        state.secondary = secondary;
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        SavedState state = (SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        setProgress(state.progress);
        setSecondaryProgress(state.secondary);
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return ProgressBar.class.getName();
    }
}
