package android.widget;

import android.animation.ObjectAnimator;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.PorterDuff;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.util.FloatProperty;
import android.view.Gravity;

public class Switch extends CompoundButton {
    private static final FloatProperty<Switch> PLACE = new FloatProperty<Switch>("place") {
        @Override
        public Float get(Switch view) {
            return view.place;
        }

        @Override
        public void setValue(Switch view, float value) {
            view.place = value;
            view.invalidate();
        }
    };

    private Drawable track;
    private Drawable thumb;
    private int leastWide;
    private int space;
    private float place;
    private boolean showsText;
    private CharSequence on;
    private CharSequence off;
    private ObjectAnimator animator;

    public Switch(Context context) {
        this(context, null);
    }

    public Switch(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.switchStyle);
    }

    public Switch(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public Switch(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.track,
            android.R.attr.thumb, android.R.attr.switchMinWidth, android.R.attr.switchPadding,
            android.R.attr.showText, android.R.attr.textOn, android.R.attr.textOff, android.R.attr.trackTint,
            android.R.attr.thumbTint}, fromTheme, style);
        setTrackDrawable(values.getDrawable(0));
        setThumbDrawable(values.getDrawable(1));
        leastWide = values.getDimensionPixelSize(2, 0);
        space = values.getDimensionPixelSize(3, 0);
        showsText = values.getBoolean(4, false);
        on = values.getText(5);
        off = values.getText(6);
        if (values.hasValue(7)) {
            setTrackTintList(values.getColorStateList(7));
        }
        if (values.hasValue(8)) {
            setThumbTintList(values.getColorStateList(8));
        }
        values.recycle();
        place = isChecked() ? 1 : 0;
        refreshDrawableState();
    }

    private Drawable use(Drawable old, Drawable next) {
        if (old != null) {
            old.setCallback(null);
        }
        if (next != null) {
            next.setCallback(this);
            next.setState(getDrawableState());
        }
        requestLayout();
        return next;
    }

    public void setTrackDrawable(Drawable drawable) {
        track = use(track, drawable);
    }

    public void setTrackResource(int id) {
        setTrackDrawable(getContext().getDrawable(id));
    }

    public Drawable getTrackDrawable() {
        return track;
    }

    public void setThumbDrawable(Drawable drawable) {
        thumb = use(thumb, drawable);
    }

    public void setThumbResource(int id) {
        setThumbDrawable(getContext().getDrawable(id));
    }

    public Drawable getThumbDrawable() {
        return thumb;
    }

    public void setTrackTintList(ColorStateList tint) {
        if (track != null) {
            track = track.mutate();
            track.setTintList(tint);
        }
    }

    public void setTrackTintMode(PorterDuff.Mode mode) {
        if (track != null) {
            track.setTintMode(mode);
        }
    }

    public void setThumbTintList(ColorStateList tint) {
        if (thumb != null) {
            thumb = thumb.mutate();
            thumb.setTintList(tint);
        }
    }

    public void setThumbTintMode(PorterDuff.Mode mode) {
        if (thumb != null) {
            thumb.setTintMode(mode);
        }
    }

    public void setSwitchMinWidth(int width) {
        leastWide = width;
        requestLayout();
    }

    public int getSwitchMinWidth() {
        return leastWide;
    }

    public void setSwitchPadding(int space) {
        this.space = space;
        requestLayout();
    }

    public int getSwitchPadding() {
        return space;
    }

    public void setThumbTextPadding(int space) {
    }

    public void setSwitchTextAppearance(Context context, int style) {
    }

    public void setSwitchTypeface(Typeface font) {
    }

    public void setSwitchTypeface(Typeface font, int style) {
    }

    public void setSplitTrack(boolean isOn) {
    }

    public void setShowText(boolean isOn) {
        showsText = isOn;
    }

    public boolean getShowText() {
        return showsText;
    }

    public void setTextOn(CharSequence text) {
        on = text;
    }

    public CharSequence getTextOn() {
        return on;
    }

    public void setTextOff(CharSequence text) {
        off = text;
    }

    public CharSequence getTextOff() {
        return off;
    }

    private int trackWidth() {
        return Math.max(leastWide, track == null ? 0 : track.getIntrinsicWidth());
    }

    private int trackHeight() {
        return Math.max(track == null ? 0 : track.getIntrinsicHeight(), thumb == null ? 0 : thumb
                .getIntrinsicHeight());
    }

    @Override
    public int getCompoundPaddingRight() {
        int more = trackWidth() + (length() > 0 ? space : 0);
        return super.getCompoundPaddingRight() + (getLayoutDirection() == LAYOUT_DIRECTION_RTL ? 0 : more);
    }

    @Override
    public int getCompoundPaddingLeft() {
        int more = trackWidth() + (length() > 0 ? space : 0);
        return super.getCompoundPaddingLeft() + (getLayoutDirection() == LAYOUT_DIRECTION_RTL ? more : 0);
    }

    @Override
    protected void onMeasure(int width, int height) {
        super.onMeasure(width, height);
        int least = trackHeight();
        if (getMeasuredHeight() < least) {
            setMeasuredDimension(getMeasuredWidth(), resolveSize(least, height));
        }
    }

    @Override
    public void setChecked(boolean isChecked) {
        boolean wasChecked = isChecked();
        super.setChecked(isChecked);
        if (wasChecked == isChecked()) {
            return;
        }
        if (animator != null) {
            animator.cancel();
        }
        float goal = isChecked() ? 1 : 0;
        if (isAttachedToWindow() && isLaidOut()) {
            animator = ObjectAnimator.ofFloat(this, PLACE, goal);
            animator.setDuration(180);
            animator.start();
        } else {
            place = goal;
            invalidate();
        }
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        int width = trackWidth();
        int height = trackHeight();
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int left = getScrollX() + (isRtl ? getPaddingLeft() : getWidth() - getPaddingRight() - width);
        int side = getGravity() & Gravity.VERTICAL_GRAVITY_MASK;
        int top = side == Gravity.TOP ? getPaddingTop() : side == Gravity.BOTTOM ? getHeight() - getPaddingBottom()
                - height : (getHeight() + getPaddingTop() - getPaddingBottom() - height) / 2;
        if (track != null) {
            int trackHeight = track.getIntrinsicHeight() > 0 ? track.getIntrinsicHeight() : height;
            int trackTop = top + (height - trackHeight) / 2;
            track.setBounds(left, trackTop, left + width, trackTop + trackHeight);
            track.draw(canvas);
        }
        if (thumb != null) {
            int size = thumb.getIntrinsicWidth();
            float way = isRtl ? 1 - place : place;
            int x = left + Math.round((width - size) * way);
            int y = top + (height - thumb.getIntrinsicHeight()) / 2;
            thumb.setBounds(x, y, x + size, y + thumb.getIntrinsicHeight());
            thumb.draw(canvas);
        }
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        int[] state = getDrawableState();
        boolean isChanged = track != null && track.setState(state);
        isChanged |= thumb != null && thumb.setState(state);
        if (isChanged) {
            invalidate();
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (track != null) {
            track.jumpToCurrentState();
        }
        if (thumb != null) {
            thumb.jumpToCurrentState();
        }
        if (animator != null) {
            animator.end();
        }
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable != null && (drawable == track || drawable == thumb) || super.verifyDrawable(drawable);
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return Switch.class.getName();
    }
}

