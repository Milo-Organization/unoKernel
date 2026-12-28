package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.PorterDuff;
import android.graphics.drawable.Drawable;
import android.os.Parcelable;
import android.util.AttributeSet;

/** A line of a list with a mark that says whether it is chosen. */
public class CheckedTextView extends TextView implements Checkable {
    private static final int[] CHECKED = {android.R.attr.state_checked};
    private boolean isChecked;
    private Drawable mark;
    private int added;

    public CheckedTextView(Context context) {
        this(context, null);
    }

    public CheckedTextView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.checkedTextViewStyle);
    }

    public CheckedTextView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public CheckedTextView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.checkMark,
            android.R.attr.checked, android.R.attr.checkMarkTint}, fromTheme, style);
        setCheckMarkDrawable(values.getDrawable(0));
        if (values.hasValue(2)) {
            setCheckMarkTintList(values.getColorStateList(2));
        }
        setChecked(values.getBoolean(1, false));
        values.recycle();
    }

    @Override
    public void toggle() {
        setChecked(!isChecked);
    }

    @Override
    public boolean isChecked() {
        return isChecked;
    }

    @Override
    public void setChecked(boolean isChecked) {
        if (this.isChecked != isChecked) {
            this.isChecked = isChecked;
            refreshDrawableState();
        }
    }

    public void setCheckMarkDrawable(int id) {
        setCheckMarkDrawable(id == 0 ? null : getContext().getDrawable(id));
    }

    public void setCheckMarkDrawable(Drawable drawable) {
        if (mark != null) {
            mark.setCallback(null);
            unscheduleDrawable(mark);
        }
        mark = drawable;
        int room = 0;
        if (drawable != null) {
            drawable.setCallback(this);
            drawable.setState(getDrawableState());
            room = drawable.getIntrinsicWidth() + 8;
        }
        setPadding(getPaddingLeft(), getPaddingTop(), getPaddingRight() - added + room, getPaddingBottom());
        added = room;
        invalidate();
    }

    public Drawable getCheckMarkDrawable() {
        return mark;
    }

    public void setCheckMarkTintList(ColorStateList tint) {
        if (mark != null) {
            mark = mark.mutate();
            mark.setTintList(tint);
        }
    }

    public void setCheckMarkTintMode(PorterDuff.Mode mode) {
        if (mark != null) {
            mark.setTintMode(mode);
        }
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        return drawable == mark && mark != null || super.verifyDrawable(drawable);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (mark != null) {
            int height = mark.getIntrinsicHeight();
            int left = getScrollX() + getWidth() - getPaddingRight() + 8;
            int top = (getHeight() - height) / 2;
            mark.setBounds(left, top, left + mark.getIntrinsicWidth(), top + height);
            mark.draw(canvas);
        }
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

    /** What stays when the screen is built anew. */
    static class SavedState extends BaseSavedState {
        boolean isChecked;

        SavedState(Parcelable above) {
            super(above);
        }
    }

    @Override
    public Parcelable onSaveInstanceState() {
        SavedState state = new SavedState(super.onSaveInstanceState());
        state.isChecked = isChecked;
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        SavedState state = (SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        setChecked(state.isChecked);
    }
}
