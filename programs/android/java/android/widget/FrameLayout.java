package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;

public class FrameLayout extends ViewGroup {
    public static class LayoutParams extends MarginLayoutParams {
        public static final int UNSPECIFIED_GRAVITY = -1;
        public int gravity = UNSPECIFIED_GRAVITY;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
                android.R.attr.layout_gravity});
            gravity = values.getInt(0, UNSPECIFIED_GRAVITY);
            values.recycle();
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, int gravity) {
            super(width, height);
            this.gravity = gravity;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
        }

        public LayoutParams(LayoutParams other) {
            super((MarginLayoutParams) other);
            gravity = other.gravity;
        }
    }

    private boolean measuresAll;

    public FrameLayout(Context context) {
        this(context, null);
    }

    public FrameLayout(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public FrameLayout(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public FrameLayout(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
            android.R.attr.measureAllChildren}, fromTheme, style);
        measuresAll = values.getBoolean(0, false);
        values.recycle();
    }

    public void setMeasureAllChildren(boolean isOn) {
        measuresAll = isOn;
    }

    public boolean getMeasureAllChildren() {
        return measuresAll;
    }

    @Deprecated
    public boolean getConsiderGoneChildrenWhenMeasuring() {
        return measuresAll;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        boolean isOpen = MeasureSpec.getMode(widthSpec) != MeasureSpec.EXACTLY || MeasureSpec.getMode(heightSpec)
                != MeasureSpec.EXACTLY;
        List<View> again = null;
        int width = 0;
        int height = 0;
        int state = 0;
        int count = getChildCount();
        for (int i = 0; i < count; i++) {
            View child = getChildAt(i);
            if (!measuresAll && child.getVisibility() == GONE) {
                continue;
            }
            measureChildWithMargins(child, widthSpec, 0, heightSpec, 0);
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            width = Math.max(width, child.getMeasuredWidth() + params.leftMargin + params.rightMargin);
            height = Math.max(height, child.getMeasuredHeight() + params.topMargin + params.bottomMargin);
            state = combineMeasuredStates(state, child.getMeasuredState());
            if (isOpen && (params.width == LayoutParams.MATCH_PARENT || params.height == LayoutParams.MATCH_PARENT)) {
                if (again == null) {
                    again = new ArrayList<>();
                }
                again.add(child);
            }
        }
        width = Math.max(width + getPaddingLeft() + getPaddingRight(), getSuggestedMinimumWidth());
        height = Math.max(height + getPaddingTop() + getPaddingBottom(), getSuggestedMinimumHeight());
        if (getForeground() != null) {
            width = Math.max(width, getForeground().getMinimumWidth());
            height = Math.max(height, getForeground().getMinimumHeight());
        }
        setMeasuredDimension(resolveSizeAndState(width, widthSpec, state), resolveSizeAndState(height, heightSpec,
                state << MEASURED_HEIGHT_STATE_SHIFT));
        if (again == null || again.size() < 2) {
            return;
        }
        // These want to be as large as this view, whose size is known only now.
        for (View child : again) {
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int besides = getPaddingLeft() + getPaddingRight() + params.leftMargin + params.rightMargin;
            int around = getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin;
            int childWidth = params.width == LayoutParams.MATCH_PARENT ? MeasureSpec.makeMeasureSpec(Math.max(0,
                    getMeasuredWidth() - besides), MeasureSpec.EXACTLY) : getChildMeasureSpec(widthSpec, besides,
                    params.width);
            int childHeight = params.height == LayoutParams.MATCH_PARENT ? MeasureSpec.makeMeasureSpec(Math.max(0,
                    getMeasuredHeight() - around), MeasureSpec.EXACTLY) : getChildMeasureSpec(heightSpec, around,
                    params.height);
            child.measure(childWidth, childHeight);
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        int innerLeft = getPaddingLeft();
        int innerTop = getPaddingTop();
        int innerRight = right - left - getPaddingRight();
        int innerBottom = bottom - top - getPaddingBottom();
        int count = getChildCount();
        for (int i = 0; i < count; i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int width = child.getMeasuredWidth();
            int height = child.getMeasuredHeight();
            int gravity = params.gravity == LayoutParams.UNSPECIFIED_GRAVITY ? Gravity.TOP | Gravity.START
                    : params.gravity;
            int x;
            int y;
            switch (Gravity.getAbsoluteGravity(gravity, getLayoutDirection()) & Gravity.HORIZONTAL_GRAVITY_MASK) {
                case Gravity.CENTER_HORIZONTAL:
                    x = innerLeft + (innerRight - innerLeft - width) / 2 + params.leftMargin - params.rightMargin;
                    break;
                case Gravity.RIGHT:
                    x = innerRight - width - params.rightMargin;
                    break;
                default:
                    x = innerLeft + params.leftMargin;
            }
            switch (gravity & Gravity.VERTICAL_GRAVITY_MASK) {
                case Gravity.CENTER_VERTICAL:
                    y = innerTop + (innerBottom - innerTop - height) / 2 + params.topMargin - params.bottomMargin;
                    break;
                case Gravity.BOTTOM:
                    y = innerBottom - height - params.bottomMargin;
                    break;
                default:
                    y = innerTop + params.topMargin;
            }
            child.layout(x, y, x + width, y + height);
        }
    }

    @Override
    protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT);
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected ViewGroup.LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        if (params instanceof LayoutParams) {
            return new LayoutParams((LayoutParams) params);
        }
        return params instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) params)
                : new LayoutParams(params);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }

    @Override
    public boolean shouldDelayChildPressedState() {
        return false;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return FrameLayout.class.getName();
    }
}
