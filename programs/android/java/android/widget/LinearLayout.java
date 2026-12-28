package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;

/** Puts its views in a row or in a column. */
public class LinearLayout extends ViewGroup {
    public static final int HORIZONTAL = 0;
    public static final int SHOW_DIVIDER_BEGINNING = 1;
    public static final int SHOW_DIVIDER_END = 4;
    public static final int SHOW_DIVIDER_MIDDLE = 2;
    public static final int SHOW_DIVIDER_NONE = 0;
    public static final int VERTICAL = 1;

    public static class LayoutParams extends MarginLayoutParams {
        public float weight;
        public int gravity = -1;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
                android.R.attr.layout_weight, android.R.attr.layout_gravity});
            weight = values.getFloat(0, 0);
            gravity = values.getInt(1, -1);
            values.recycle();
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, float weight) {
            super(width, height);
            this.weight = weight;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
        }

        public LayoutParams(LayoutParams other) {
            super((MarginLayoutParams) other);
            weight = other.weight;
            gravity = other.gravity;
        }

        public String debug(String above) {
            return above + "LinearLayout.LayoutParams={width=" + width + ", height=" + height + " weight=" + weight
                    + "}";
        }
    }

    private int orientation;
    private int gravity = Gravity.START | Gravity.TOP;
    private boolean alignsBaselines = true;
    private int baselineChild = -1;
    private float weightSum = -1;
    private boolean usesLargest;
    private int length;
    private Drawable divider;
    private int dividerSize;
    private int dividerPadding;
    private int dividers;
    private int ascent;

    public LinearLayout(Context context) {
        this(context, null);
    }

    public LinearLayout(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public LinearLayout(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public LinearLayout(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.orientation,
            android.R.attr.gravity, android.R.attr.baselineAligned, android.R.attr.weightSum,
            android.R.attr.baselineAlignedChildIndex, android.R.attr.measureWithLargestChild,
            android.R.attr.divider, android.R.attr.showDividers, android.R.attr.dividerPadding}, fromTheme, style);
        orientation = values.getInt(0, HORIZONTAL);
        if (values.hasValue(1)) {
            setGravity(values.getInt(1, 0));
        }
        alignsBaselines = values.getBoolean(2, true);
        weightSum = values.getFloat(3, -1);
        baselineChild = values.getInt(4, -1);
        usesLargest = values.getBoolean(5, false);
        dividers = values.getInt(7, SHOW_DIVIDER_NONE);
        dividerPadding = values.getDimensionPixelSize(8, 0);
        setDividerDrawable(values.getDrawable(6));
        values.recycle();
    }

    public void setOrientation(int orientation) {
        if (this.orientation != orientation) {
            this.orientation = orientation;
            requestLayout();
        }
    }

    public int getOrientation() {
        return orientation;
    }

    public void setGravity(int wanted) {
        int next = wanted;
        if ((next & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK) == 0) {
            next |= Gravity.START;
        }
        if ((next & Gravity.VERTICAL_GRAVITY_MASK) == 0) {
            next |= Gravity.TOP;
        }
        if (gravity != next) {
            gravity = next;
            requestLayout();
        }
    }

    public int getGravity() {
        return gravity;
    }

    public void setHorizontalGravity(int side) {
        setGravity(gravity & ~Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK | side
                & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK);
    }

    public void setVerticalGravity(int side) {
        setGravity(gravity & ~Gravity.VERTICAL_GRAVITY_MASK | side & Gravity.VERTICAL_GRAVITY_MASK);
    }

    public void setBaselineAligned(boolean isOn) {
        alignsBaselines = isOn;
    }

    public boolean isBaselineAligned() {
        return alignsBaselines;
    }

    public void setBaselineAlignedChildIndex(int index) {
        baselineChild = index;
    }

    public int getBaselineAlignedChildIndex() {
        return baselineChild;
    }

    public void setMeasureWithLargestChildEnabled(boolean isOn) {
        usesLargest = isOn;
    }

    public boolean isMeasureWithLargestChildEnabled() {
        return usesLargest;
    }

    public void setWeightSum(float sum) {
        weightSum = Math.max(0, sum);
    }

    public float getWeightSum() {
        return weightSum;
    }

    // ---- Lines between the views ----

    public void setDividerDrawable(Drawable drawable) {
        if (divider == drawable) {
            return;
        }
        divider = drawable;
        dividerSize = drawable == null ? 0 : Math.max(0, orientation == VERTICAL ? drawable.getIntrinsicHeight()
                : drawable.getIntrinsicWidth());
        setWillNotDraw(drawable == null);
        requestLayout();
    }

    public Drawable getDividerDrawable() {
        return divider;
    }

    public void setShowDividers(int where) {
        if (dividers != where) {
            dividers = where;
            setWillNotDraw(divider == null);
            requestLayout();
        }
    }

    public int getShowDividers() {
        return dividers;
    }

    public void setDividerPadding(int padding) {
        dividerPadding = padding;
        requestLayout();
    }

    public int getDividerPadding() {
        return dividerPadding;
    }

    private int dividerLength() {
        return divider == null ? 0 : orientation == VERTICAL ? Math.max(0, divider.getIntrinsicHeight())
                : Math.max(0, divider.getIntrinsicWidth());
    }

    private boolean hasDividerBefore(int index) {
        if (divider == null || dividers == 0) {
            return false;
        }
        boolean isFirst = true;
        for (int i = index - 1; i >= 0; i--) {
            if (getChildAt(i).getVisibility() != GONE) {
                isFirst = false;
                break;
            }
        }
        return (dividers & (isFirst ? SHOW_DIVIDER_BEGINNING : SHOW_DIVIDER_MIDDLE)) != 0;
    }

    private boolean hasDividerAfter() {
        return divider != null && (dividers & SHOW_DIVIDER_END) != 0;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        if (divider == null || dividers == 0) {
            return;
        }
        int size = dividerLength();
        View last = null;
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL && orientation == HORIZONTAL;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            last = child;
            if (hasDividerBefore(i)) {
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                drawDivider(canvas, orientation == VERTICAL ? child.getTop() - params.topMargin - size : isRtl ? child
                        .getRight() + params.rightMargin : child.getLeft() - params.leftMargin - size, size);
            }
        }
        if (hasDividerAfter() && last != null) {
            LayoutParams params = (LayoutParams) last.getLayoutParams();
            drawDivider(canvas, orientation == VERTICAL ? last.getBottom() + params.bottomMargin : isRtl ? last
                    .getLeft() - params.leftMargin - size : last.getRight() + params.rightMargin, size);
        }
    }

    private void drawDivider(Canvas canvas, int at, int size) {
        if (orientation == VERTICAL) {
            divider.setBounds(getPaddingLeft() + dividerPadding, at, getWidth() - getPaddingRight() - dividerPadding,
                    at + size);
        } else {
            divider.setBounds(at, getPaddingTop() + dividerPadding, at + size, getHeight() - getPaddingBottom()
                    - dividerPadding);
        }
        divider.draw(canvas);
    }

    // ---- Measuring ----

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        if (orientation == VERTICAL) {
            measureColumn(widthSpec, heightSpec);
        } else {
            measureRow(widthSpec, heightSpec);
        }
    }

    private void measureColumn(int widthSpec, int heightSpec) {
        int widthMode = MeasureSpec.getMode(widthSpec);
        int heightMode = MeasureSpec.getMode(heightSpec);
        int count = getChildCount();
        int widest = 0;
        int used = 0;
        int state = 0;
        int tallest = 0;
        float weights = 0;
        boolean hasSkipped = false;
        boolean matchesWidth = false;
        for (int i = 0; i < count; i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            if (hasDividerBefore(i)) {
                used += dividerLength();
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            weights += params.weight;
            boolean onlyRest = params.height == 0 && params.weight > 0;
            if (onlyRest && heightMode == MeasureSpec.EXACTLY) {
                // It gets a part of the rest later, so there is no need to ask it now.
                used += params.topMargin + params.bottomMargin;
                hasSkipped = true;
            } else {
                if (onlyRest) {
                    params.height = LayoutParams.WRAP_CONTENT;
                }
                measureChildWithMargins(child, widthSpec, 0, heightSpec, weights == 0 ? used : 0);
                int height = child.getMeasuredHeight();
                if (onlyRest) {
                    params.height = 0;
                }
                used += Math.max(0, height + params.topMargin + params.bottomMargin);
                tallest = Math.max(tallest, height);
            }
            boolean fills = params.width == LayoutParams.MATCH_PARENT;
            matchesWidth |= widthMode != MeasureSpec.EXACTLY && fills;
            int width = child.getMeasuredWidth() + params.leftMargin + params.rightMargin;
            widest = Math.max(widest, width);
            state = combineMeasuredStates(state, child.getMeasuredState());
        }
        if (used > 0 && hasDividerAfter()) {
            used += dividerLength();
        }
        if (usesLargest && heightMode != MeasureSpec.EXACTLY) {
            used = 0;
            for (int i = 0; i < count; i++) {
                View child = getChildAt(i);
                if (child.getVisibility() != GONE) {
                    LayoutParams params = (LayoutParams) child.getLayoutParams();
                    used += (params.weight > 0 ? tallest : child.getMeasuredHeight()) + params.topMargin
                            + params.bottomMargin;
                }
            }
        }
        used += getPaddingTop() + getPaddingBottom();
        int heightAndState = resolveSizeAndState(Math.max(used, getSuggestedMinimumHeight()), heightSpec, 0);
        int rest = (heightAndState & MEASURED_SIZE_MASK) - used;
        if (hasSkipped || rest != 0 && weights > 0) {
            float left = weightSum > 0 ? weightSum : weights;
            used = 0;
            widest = 0;
            for (int i = 0; i < count; i++) {
                View child = getChildAt(i);
                if (child.getVisibility() == GONE) {
                    continue;
                }
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                if (params.weight > 0) {
                    int share = (int) (params.weight * rest / left);
                    rest -= share;
                    left -= params.weight;
                    int height = usesLargest && heightMode != MeasureSpec.EXACTLY ? tallest : params.height == 0
                            && heightMode == MeasureSpec.EXACTLY ? share : child.getMeasuredHeight() + share;
                    int childWidth = getChildMeasureSpec(widthSpec, getPaddingLeft() + getPaddingRight()
                            + params.leftMargin + params.rightMargin, params.width);
                    child.measure(childWidth, MeasureSpec.makeMeasureSpec(Math.max(0, height), MeasureSpec.EXACTLY));
                    state = combineMeasuredStates(state, child.getMeasuredState() & MEASURED_STATE_MASK
                            >> MEASURED_HEIGHT_STATE_SHIFT);
                }
                widest = Math.max(widest, child.getMeasuredWidth() + params.leftMargin + params.rightMargin);
            }
        }
        length = total();
        widest = Math.max(widest + getPaddingLeft() + getPaddingRight(), getSuggestedMinimumWidth());
        setMeasuredDimension(resolveSizeAndState(widest, widthSpec, state), heightAndState);
        if (matchesWidth) {
            stretch(heightSpec, true);
        }
    }

    /** How much of the length the views use, with the lines between them. */
    private int total() {
        int sum = 0;
        int count = getChildCount();
        for (int i = 0; i < count; i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            sum += hasDividerBefore(i) ? dividerLength() : 0;
            sum += orientation == VERTICAL ? child.getMeasuredHeight() + params.topMargin + params.bottomMargin
                    : child.getMeasuredWidth() + params.leftMargin + params.rightMargin;
        }
        if (sum > 0 && hasDividerAfter()) {
            sum += dividerLength();
        }
        return sum + (orientation == VERTICAL ? getPaddingTop() + getPaddingBottom() : getPaddingLeft()
                + getPaddingRight());
    }

    /** Gives views that want to be as wide or as high as this one their size, which is known only now. */
    private void stretch(int otherSpec, boolean isWidth) {
        int exact = MeasureSpec.makeMeasureSpec(isWidth ? getMeasuredWidth() : getMeasuredHeight(),
                MeasureSpec.EXACTLY);
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            if (child.getVisibility() == GONE) {
                continue;
            }
            if (isWidth && params.width == LayoutParams.MATCH_PARENT) {
                int old = params.height;
                params.height = child.getMeasuredHeight();
                measureChildWithMargins(child, exact, 0, otherSpec, 0);
                params.height = old;
            } else if (!isWidth && params.height == LayoutParams.MATCH_PARENT) {
                int old = params.width;
                params.width = child.getMeasuredWidth();
                measureChildWithMargins(child, otherSpec, 0, exact, 0);
                params.width = old;
            }
        }
    }

    private void measureRow(int widthSpec, int heightSpec) {
        int widthMode = MeasureSpec.getMode(widthSpec);
        int heightMode = MeasureSpec.getMode(heightSpec);
        int count = getChildCount();
        int used = 0;
        int state = 0;
        int widest = 0;
        float weights = 0;
        boolean hasSkipped = false;
        boolean matchesHeight = false;
        for (int i = 0; i < count; i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            if (hasDividerBefore(i)) {
                used += dividerLength();
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            weights += params.weight;
            boolean onlyRest = params.width == 0 && params.weight > 0;
            if (onlyRest && widthMode == MeasureSpec.EXACTLY) {
                used += params.leftMargin + params.rightMargin;
                hasSkipped = true;
            } else {
                if (onlyRest) {
                    params.width = LayoutParams.WRAP_CONTENT;
                }
                measureChildWithMargins(child, widthSpec, weights == 0 ? used : 0, heightSpec, 0);
                if (onlyRest) {
                    params.width = 0;
                }
                used += Math.max(0, child.getMeasuredWidth() + params.leftMargin + params.rightMargin);
                widest = Math.max(widest, child.getMeasuredWidth());
            }
            matchesHeight |= heightMode != MeasureSpec.EXACTLY && params.height == LayoutParams.MATCH_PARENT;
            state = combineMeasuredStates(state, child.getMeasuredState());
        }
        if (used > 0 && hasDividerAfter()) {
            used += dividerLength();
        }
        if (usesLargest && widthMode != MeasureSpec.EXACTLY) {
            used = 0;
            for (int i = 0; i < count; i++) {
                View child = getChildAt(i);
                if (child.getVisibility() != GONE) {
                    LayoutParams params = (LayoutParams) child.getLayoutParams();
                    used += (params.weight > 0 ? widest : child.getMeasuredWidth()) + params.leftMargin
                            + params.rightMargin;
                }
            }
        }
        used += getPaddingLeft() + getPaddingRight();
        int widthAndState = resolveSizeAndState(Math.max(used, getSuggestedMinimumWidth()), widthSpec, 0);
        int rest = (widthAndState & MEASURED_SIZE_MASK) - used;
        if (hasSkipped || rest != 0 && weights > 0) {
            float left = weightSum > 0 ? weightSum : weights;
            for (int i = 0; i < count; i++) {
                View child = getChildAt(i);
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                if (child.getVisibility() == GONE || params.weight <= 0) {
                    continue;
                }
                int share = (int) (params.weight * rest / left);
                rest -= share;
                left -= params.weight;
                int width = usesLargest && widthMode != MeasureSpec.EXACTLY ? widest : params.width == 0 && widthMode
                        == MeasureSpec.EXACTLY ? share : child.getMeasuredWidth() + share;
                int childHeight = getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom()
                        + params.topMargin + params.bottomMargin, params.height);
                child.measure(MeasureSpec.makeMeasureSpec(Math.max(0, width), MeasureSpec.EXACTLY), childHeight);
                state = combineMeasuredStates(state, child.getMeasuredState());
            }
        }
        measureHeight(widthAndState, heightSpec, state);
        length = total();
        if (matchesHeight) {
            stretch(widthSpec, false);
        }
    }

    private void measureHeight(int widthAndState, int heightSpec, int state) {
        int highest = 0;
        int above = 0;
        int below = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int margins = params.topMargin + params.bottomMargin;
            highest = Math.max(highest, child.getMeasuredHeight() + margins);
            int base = alignsBaselines && params.height != LayoutParams.MATCH_PARENT ? child.getBaseline() : -1;
            int side = (params.gravity < 0 ? gravity : params.gravity) & Gravity.VERTICAL_GRAVITY_MASK;
            if (base >= 0 && side == Gravity.TOP) {
                above = Math.max(above, base + params.topMargin);
                below = Math.max(below, child.getMeasuredHeight() - base + params.bottomMargin);
            }
        }
        ascent = above;
        highest = Math.max(highest, above + below);
        highest = Math.max(highest + getPaddingTop() + getPaddingBottom(), getSuggestedMinimumHeight());
        setMeasuredDimension(widthAndState | state & MEASURED_STATE_MASK, resolveSizeAndState(highest, heightSpec,
                state << MEASURED_HEIGHT_STATE_SHIFT));
    }

    // ---- Placing ----

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        if (orientation == VERTICAL) {
            layoutColumn(right - left, bottom - top);
        } else {
            layoutRow(right - left, bottom - top);
        }
    }

    private void layoutColumn(int width, int height) {
        int side = gravity & Gravity.VERTICAL_GRAVITY_MASK;
        int y = side == Gravity.BOTTOM ? getPaddingTop() + height - length : side == Gravity.CENTER_VERTICAL
                ? getPaddingTop() + (height - length) / 2 : getPaddingTop();
        int innerLeft = getPaddingLeft();
        int innerRight = width - getPaddingRight();
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int childWidth = child.getMeasuredWidth();
            int across = Gravity.getAbsoluteGravity(params.gravity < 0 ? gravity : params.gravity,
                    getLayoutDirection()) & Gravity.HORIZONTAL_GRAVITY_MASK;
            int x = across == Gravity.CENTER_HORIZONTAL ? innerLeft + (innerRight - innerLeft - childWidth) / 2
                    + params.leftMargin - params.rightMargin : across == Gravity.RIGHT ? innerRight - childWidth
                    - params.rightMargin : innerLeft + params.leftMargin;
            if (hasDividerBefore(i)) {
                y += dividerLength();
            }
            y += params.topMargin;
            child.layout(x, y, x + childWidth, y + child.getMeasuredHeight());
            y += child.getMeasuredHeight() + params.bottomMargin;
        }
    }

    private void layoutRow(int width, int height) {
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int side = Gravity.getAbsoluteGravity(gravity, getLayoutDirection()) & Gravity.HORIZONTAL_GRAVITY_MASK;
        int x = side == Gravity.RIGHT ? getPaddingLeft() + width - length : side == Gravity.CENTER_HORIZONTAL
                ? getPaddingLeft() + (width - length) / 2 : getPaddingLeft();
        int innerTop = getPaddingTop();
        int innerBottom = height - getPaddingBottom();
        int count = getChildCount();
        for (int n = 0; n < count; n++) {
            int i = isRtl ? count - 1 - n : n;
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int childHeight = child.getMeasuredHeight();
            int along = (params.gravity < 0 ? gravity : params.gravity) & Gravity.VERTICAL_GRAVITY_MASK;
            int y = innerTop + params.topMargin;
            if (along == Gravity.CENTER_VERTICAL) {
                y = innerTop + (innerBottom - innerTop - childHeight) / 2 + params.topMargin - params.bottomMargin;
            } else if (along == Gravity.BOTTOM) {
                y = innerBottom - childHeight - params.bottomMargin;
            } else if (alignsBaselines && params.height != LayoutParams.MATCH_PARENT && child.getBaseline() >= 0) {
                y = innerTop + ascent - child.getBaseline();
            }
            if (!isRtl && hasDividerBefore(i)) {
                x += dividerLength();
            }
            x += params.leftMargin;
            child.layout(x, y, x + child.getMeasuredWidth(), y + childHeight);
            x += child.getMeasuredWidth() + params.rightMargin;
            if (isRtl && hasDividerBefore(i)) {
                x += dividerLength();
            }
        }
    }

    @Override
    public int getBaseline() {
        if (baselineChild < 0) {
            return orientation == HORIZONTAL && alignsBaselines && ascent > 0 ? getPaddingTop() + ascent : super
                    .getBaseline();
        }
        View child = getChildAt(baselineChild);
        if (child == null || child.getBaseline() < 0) {
            return -1;
        }
        int top = getPaddingTop();
        if (orientation == VERTICAL) {
            for (int i = 0; i < baselineChild; i++) {
                View each = getChildAt(i);
                if (each.getVisibility() != GONE) {
                    LayoutParams params = (LayoutParams) each.getLayoutParams();
                    top += each.getMeasuredHeight() + params.topMargin + params.bottomMargin;
                }
            }
        }
        return top + ((LayoutParams) child.getLayoutParams()).topMargin + child.getBaseline();
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(orientation == HORIZONTAL ? LayoutParams.WRAP_CONTENT : LayoutParams.MATCH_PARENT,
                LayoutParams.WRAP_CONTENT);
    }

    @Override
    protected LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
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
        return LinearLayout.class.getName();
    }
}
