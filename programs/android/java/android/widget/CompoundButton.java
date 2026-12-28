package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.PorterDuff;
import android.graphics.drawable.Drawable;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.view.Gravity;

/** A button that is on or off. */
public abstract class CompoundButton extends Button implements Checkable {
    private static final int[] CHECKED = {android.R.attr.state_checked};

    public interface OnCheckedChangeListener {
        void onCheckedChanged(CompoundButton button, boolean isChecked);
    }

    private boolean isChecked;
    private boolean isTelling;
    private Drawable mark;
    private ColorStateList tint;
    private PorterDuff.Mode tintMode;
    private OnCheckedChangeListener listener;
    OnCheckedChangeListener groupListener;

    public CompoundButton(Context context) {
        this(context, null);
    }

    public CompoundButton(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public CompoundButton(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public CompoundButton(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.button,
            android.R.attr.checked, android.R.attr.buttonTint}, fromTheme, style);
        if (values.hasValue(2)) {
            tint = values.getColorStateList(2);
        }
        Drawable drawable = values.getDrawable(0);
        if (drawable != null) {
            setButtonDrawable(drawable);
        }
        setChecked(values.getBoolean(1, false));
        values.recycle();
    }

    @Override
    public void toggle() {
        setChecked(!isChecked);
    }

    @Override
    public boolean performClick() {
        toggle();
        return super.performClick();
    }

    @Override
    public boolean isChecked() {
        return isChecked;
    }

    @Override
    public void setChecked(boolean isChecked) {
        if (this.isChecked == isChecked) {
            return;
        }
        this.isChecked = isChecked;
        refreshDrawableState();
        if (isTelling) {
            return;
        }
        isTelling = true;
        if (listener != null) {
            listener.onCheckedChanged(this, isChecked);
        }
        if (groupListener != null) {
            groupListener.onCheckedChanged(this, isChecked);
        }
        isTelling = false;
    }

    public void setOnCheckedChangeListener(OnCheckedChangeListener listener) {
        this.listener = listener;
    }

    public void setButtonDrawable(int id) {
        setButtonDrawable(id == 0 ? null : getContext().getDrawable(id));
    }

    public void setButtonDrawable(Drawable drawable) {
        if (mark != null) {
            mark.setCallback(null);
            unscheduleDrawable(mark);
        }
        mark = drawable;
        if (drawable != null) {
            drawable.setCallback(this);
            drawable.setState(getDrawableState());
            setMinHeight(Math.max(getMinHeight(), drawable.getIntrinsicHeight()));
            tintMark();
        }
        invalidate();
    }

    public Drawable getButtonDrawable() {
        return mark;
    }

    private void tintMark() {
        if (mark != null && (tint != null || tintMode != null)) {
            mark = mark.mutate();
            mark.setTintList(tint);
            if (tintMode != null) {
                mark.setTintMode(tintMode);
            }
            mark.setState(getDrawableState());
        }
    }

    public void setButtonTintList(ColorStateList tint) {
        this.tint = tint;
        tintMark();
    }

    public ColorStateList getButtonTintList() {
        return tint;
    }

    public void setButtonTintMode(PorterDuff.Mode mode) {
        tintMode = mode;
        tintMark();
    }

    public PorterDuff.Mode getButtonTintMode() {
        return tintMode;
    }

    private boolean isRtlNow() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL;
    }

    private int markRoom() {
        return mark == null ? 0 : mark.getIntrinsicWidth();
    }

    @Override
    public int getCompoundPaddingLeft() {
        return super.getCompoundPaddingLeft() + (isRtlNow() ? 0 : markRoom());
    }

    @Override
    public int getCompoundPaddingRight() {
        return super.getCompoundPaddingRight() + (isRtlNow() ? markRoom() : 0);
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable == mark && mark != null || super.verifyDrawable(drawable);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        if (mark != null) {
            int width = mark.getIntrinsicWidth();
            int height = mark.getIntrinsicHeight();
            int side = getGravity() & Gravity.VERTICAL_GRAVITY_MASK;
            int top = side == Gravity.BOTTOM ? getHeight() - height : side == Gravity.TOP ? 0 : (getHeight() - height)
                    / 2;
            int left = isRtlNow() ? getWidth() - width : 0;
            mark.setBounds(left, top, left + width, top + height);
            if (getBackground() != null) {
                getBackground().setHotspotBounds(left, top, left + width, top + height);
            }
            canvas.save();
            canvas.translate(getScrollX(), getScrollY());
            mark.draw(canvas);
            canvas.restore();
        }
        super.onDraw(canvas);
    }

    @Override
    protected int[] onCreateDrawableState(int extra) {
        int[] state = super.onCreateDrawableState(extra + 1);
        return isChecked ? mergeDrawableStates(state, CHECKED) : state;
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        if (mark != null && mark.setState(getDrawableState())) {
            invalidate();
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (mark != null) {
            mark.jumpToCurrentState();
        }
    }

    @Override
    public Parcelable onSaveInstanceState() {
        CheckedTextView.SavedState state = new CheckedTextView.SavedState(super.onSaveInstanceState());
        state.isChecked = isChecked;
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        CheckedTextView.SavedState state = (CheckedTextView.SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        setChecked(state.isChecked);
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return CompoundButton.class.getName();
    }
}
