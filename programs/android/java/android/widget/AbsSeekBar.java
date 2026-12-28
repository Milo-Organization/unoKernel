package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.PorterDuff;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.KeyEvent;
import android.view.MotionEvent;

/** A bar whose value the user can change. */
public abstract class AbsSeekBar extends ProgressBar {
    private Drawable thumb;
    private Drawable mark;
    private int thumbOffset;
    private int step = 1;
    private boolean isDragging;
    private float alphaWhenOff = 0.4f;
    boolean isChangeable = true;

    public AbsSeekBar(Context context) {
        super(context);
    }

    public AbsSeekBar(Context context, AttributeSet attributes) {
        super(context, attributes);
    }

    public AbsSeekBar(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public AbsSeekBar(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.thumb,
            android.R.attr.thumbOffset, android.R.attr.thumbTint, android.R.attr.tickMark,
            android.R.attr.tickMarkTint, android.R.attr.disabledAlpha}, fromTheme, style);
        setThumb(values.getDrawable(0));
        thumbOffset = values.getDimensionPixelOffset(1, thumbOffset);
        if (values.hasValue(2)) {
            setThumbTintList(values.getColorStateList(2));
        }
        setTickMark(values.getDrawable(3));
        if (values.hasValue(4)) {
            setTickMarkTintList(values.getColorStateList(4));
        }
        alphaWhenOff = values.getFloat(5, alphaWhenOff);
        values.recycle();
        setFocusable(true);
    }

    public void setThumb(Drawable drawable) {
        if (thumb != null && thumb != drawable) {
            thumb.setCallback(null);
        }
        if (drawable != null) {
            drawable.setCallback(this);
            thumbOffset = drawable.getIntrinsicWidth() / 2;
            drawable.setState(getDrawableState());
        }
        thumb = drawable;
        requestLayout();
        invalidate();
    }

    public Drawable getThumb() {
        return thumb;
    }

    public void setThumbTintList(ColorStateList tint) {
        if (thumb != null) {
            thumb = thumb.mutate();
            thumb.setTintList(tint);
        }
    }

    public ColorStateList getThumbTintList() {
        return null;
    }

    public void setThumbTintMode(PorterDuff.Mode mode) {
        if (thumb != null) {
            thumb.setTintMode(mode);
        }
    }

    public int getThumbOffset() {
        return thumbOffset;
    }

    public void setThumbOffset(int offset) {
        thumbOffset = offset;
        invalidate();
    }

    public void setSplitTrack(boolean isOn) {
    }

    public boolean getSplitTrack() {
        return false;
    }

    public void setTickMark(Drawable drawable) {
        mark = drawable;
        invalidate();
    }

    public Drawable getTickMark() {
        return mark;
    }

    public void setTickMarkTintList(ColorStateList tint) {
        if (mark != null) {
            mark = mark.mutate();
            mark.setTintList(tint);
        }
    }

    public void setKeyProgressIncrement(int step) {
        this.step = Math.abs(step);
    }

    public int getKeyProgressIncrement() {
        return step;
    }

    @Override
    public synchronized void setMin(int value) {
        super.setMin(value);
        chooseStep();
    }

    @Override
    public synchronized void setMax(int value) {
        super.setMax(value);
        chooseStep();
    }

    private void chooseStep() {
        int range = getMax() - getMin();
        if (step == 0 || range / step > 20) {
            setKeyProgressIncrement(Math.max(1, Math.round(range / 20f)));
        }
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable != null && drawable == thumb || super.verifyDrawable(drawable);
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        Drawable bar = getProgressDrawable();
        if (bar != null && alphaWhenOff < 1) {
            bar.setAlpha(isEnabled() ? 255 : (int) (255 * alphaWhenOff));
        }
        if (thumb != null && thumb.isStateful() && thumb.setState(getDrawableState())) {
            invalidate();
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (thumb != null) {
            thumb.jumpToCurrentState();
        }
    }

    @Override
    protected synchronized void onMeasure(int widthSpec, int heightSpec) {
        Drawable bar = getCurrentDrawable();
        int high = thumb == null ? 0 : thumb.getIntrinsicHeight();
        int width = 0;
        int height = 0;
        if (bar != null) {
            width = Math.max(leastWide, Math.min(mostWide, bar.getIntrinsicWidth()));
            height = Math.max(high, Math.max(leastHigh, Math.min(mostHigh, bar.getIntrinsicHeight())));
        }
        setMeasuredDimension(resolveSizeAndState(width + getPaddingLeft() + getPaddingRight(), widthSpec, 0),
                resolveSizeAndState(height + getPaddingTop() + getPaddingBottom(), heightSpec, 0));
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        // The bar is thinner than its thumb, so it is centered.
        Drawable bar = getCurrentDrawable();
        int inner = height - getPaddingTop() - getPaddingBottom();
        if (bar != null && thumb != null) {
            int high = Math.min(mostHigh, inner);
            int top = (inner - high) / 2;
            bar.setBounds(0, top, width - getPaddingLeft() - getPaddingRight(), top + high);
        }
    }

    private int room() {
        return getWidth() - getPaddingLeft() - getPaddingRight() - (thumb == null ? 0 : thumb.getIntrinsicWidth())
                + thumbOffset * 2;
    }

    private int thumbX(float part) {
        float way = isTurned() ? 1 - part : part;
        return getPaddingLeft() - thumbOffset + Math.round(way * room());
    }

    @Override
    protected synchronized void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int count = getMax() - getMin();
        if (mark != null && count > 1) {
            int width = Math.max(1, mark.getIntrinsicWidth());
            int height = Math.max(1, mark.getIntrinsicHeight());
            for (int i = 0; i <= count; i++) {
                int x = getPaddingLeft() + (getWidth() - getPaddingLeft() - getPaddingRight()) * i / count - width
                        / 2;
                int y = (getHeight() - height) / 2;
                mark.setBounds(x, y, x + width, y + height);
                mark.draw(canvas);
            }
        }
        if (thumb != null) {
            int x = thumbX(shownPart());
            int y = getPaddingTop() + (getHeight() - getPaddingTop() - getPaddingBottom() - thumb
                    .getIntrinsicHeight()) / 2;
            thumb.setBounds(x, y, x + thumb.getIntrinsicWidth(), y + thumb.getIntrinsicHeight());
            if (getBackground() != null) {
                getBackground().setHotspotBounds(x, y, x + thumb.getIntrinsicWidth(), y + thumb
                        .getIntrinsicHeight());
            }
            thumb.draw(canvas);
        }
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (!isChangeable || !isEnabled()) {
            return false;
        }
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                setPressed(true);
                isDragging = true;
                if (getParent() != null) {
                    getParent().requestDisallowInterceptTouchEvent(true);
                }
                onStart();
                follow(event);
                return true;
            case MotionEvent.ACTION_MOVE:
                if (isDragging) {
                    follow(event);
                }
                return true;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                if (isDragging) {
                    if (event.getActionMasked() == MotionEvent.ACTION_UP) {
                        follow(event);
                    }
                    isDragging = false;
                    onStop();
                }
                setPressed(false);
                return true;
            default:
                return true;
        }
    }

    private void follow(MotionEvent event) {
        int width = Math.max(1, getWidth() - getPaddingLeft() - getPaddingRight());
        float part = Math.max(0, Math.min(1, (event.getX() - getPaddingLeft()) / width));
        part = isTurned() ? 1 - part : part;
        setHotspot(event);
        change(getMin() + Math.round(part * (getMax() - getMin())), false, true);
    }

    private void setHotspot(MotionEvent event) {
        if (getBackground() != null) {
            getBackground().setHotspot(event.getX(), event.getY());
        }
    }

    void onStart() {
    }

    void onStop() {
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (isEnabled() && isChangeable) {
            int distance = step;
            switch (code) {
                case KeyEvent.KEYCODE_DPAD_LEFT:
                case KeyEvent.KEYCODE_MINUS:
                    distance = -distance;
                    // It goes on like the other direction.
                case KeyEvent.KEYCODE_DPAD_RIGHT:
                case KeyEvent.KEYCODE_PLUS:
                case KeyEvent.KEYCODE_EQUALS:
                    if (change(getProgress() + (isTurned() ? -distance : distance), true, true)) {
                        return true;
                    }
                    break;
                default:
            }
        }
        return super.onKeyDown(code, event);
    }
}
