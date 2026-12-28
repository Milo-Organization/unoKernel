package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.LayerDrawable;
import android.util.AttributeSet;

/** Some stars, of which the user chooses a number. */
public class RatingBar extends AbsSeekBar {
    private static final int SPACE = 4;

    public interface OnRatingBarChangeListener {
        void onRatingChanged(RatingBar bar, float rating, boolean byUser);
    }

    private int stars = 5;
    private int parts = 2;
    private OnRatingBarChangeListener listener;

    private ColorStateList fullColor;
    private ColorStateList emptyColor;

    public RatingBar(Context context) {
        this(context, null);
    }

    public RatingBar(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.ratingBarStyle);
    }

    public RatingBar(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public RatingBar(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.numStars,
            android.R.attr.isIndicator, android.R.attr.rating, android.R.attr.stepSize,
            android.R.attr.progressTint, android.R.attr.progressBackgroundTint}, fromTheme, style);
        fullColor = values.getColorStateList(4);
        emptyColor = values.getColorStateList(5);
        stars = Math.max(1, values.getInt(0, stars));
        setIsIndicator(values.getBoolean(1, false));
        float rating = values.getFloat(2, -1);
        setStepSize(values.getFloat(3, 0.5f));
        values.recycle();
        if (rating >= 0) {
            setRating(rating);
        }
    }

    public void setOnRatingBarChangeListener(OnRatingBarChangeListener listener) {
        this.listener = listener;
    }

    public OnRatingBarChangeListener getOnRatingBarChangeListener() {
        return listener;
    }

    public void setIsIndicator(boolean isOn) {
        isChangeable = !isOn;
        setFocusable(!isOn);
    }

    public boolean isIndicator() {
        return !isChangeable;
    }

    public void setNumStars(int count) {
        if (count > 0) {
            float step = getStepSize();
            stars = count;
            setStepSize(step);
            requestLayout();
        }
    }

    public int getNumStars() {
        return stars;
    }

    public void setRating(float rating) {
        setProgress(Math.round(rating * parts));
    }

    public float getRating() {
        return (float) getProgress() / parts;
    }

    public void setStepSize(float step) {
        if (step <= 0) {
            return;
        }
        float rating = getRating();
        parts = Math.max(1, Math.round(1 / step));
        setMax(stars * parts);
        setRating(rating);
    }

    public float getStepSize() {
        return 1f / parts;
    }

    @Override
    void onProgress(boolean byUser) {
        if (listener != null) {
            listener.onRatingChanged(this, getRating(), byUser);
        }
    }

    private int size() {
        return Math.max(12, getHeight() - getPaddingTop() - getPaddingBottom() - SPACE);
    }

    @Override
    protected synchronized void onMeasure(int widthSpec, int heightSpec) {
        int high = Math.max(leastHigh, 16);
        int height = resolveSize(high + getPaddingTop() + getPaddingBottom(), heightSpec);
        int size = height - getPaddingTop() - getPaddingBottom();
        setMeasuredDimension(resolveSize(size * stars + getPaddingLeft() + getPaddingRight(), widthSpec), height);
    }

    @Override
    protected synchronized void onDraw(Canvas canvas) {
        Drawable star = getProgressDrawable();
        if (star == null) {
            return;
        }
        int size = size();
        int step = (getWidth() - getPaddingLeft() - getPaddingRight()) / stars;
        Drawable full = star;
        if (star instanceof LayerDrawable) {
            LayerDrawable both = (LayerDrawable) star;
            star = both.findDrawableByLayerId(android.R.id.background);
            full = both.findDrawableByLayerId(android.R.id.progress);
            if (star == null || full == null) {
                return;
            }
        }
        float rating = getRating();
        for (int i = 0; i < stars; i++) {
            int place = isTurned() ? stars - 1 - i : i;
            int x = getPaddingLeft() + place * step + (step - size) / 2;
            int y = getPaddingTop() + (getHeight() - getPaddingTop() - getPaddingBottom() - size) / 2;
            star.setBounds(x, y, x + size, y + size);
            if (star == full) {
                star.setTintList(emptyColor);
            }
            star.draw(canvas);
            float part = Math.max(0, Math.min(1, rating - i));
            if (part > 0) {
                canvas.save();
                int wide = Math.round(size * part);
                canvas.clipRect(isTurned() ? x + size - wide : x, y, isTurned() ? x + size : x + wide, y + size);
                if (star == full) {
                    star.setTintList(fullColor);
                }
                full.setBounds(x, y, x + size, y + size);
                full.draw(canvas);
                canvas.restore();
            }
        }
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return RatingBar.class.getName();
    }
}
