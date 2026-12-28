package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

public class TableRow extends LinearLayout {
    public static class LayoutParams extends LinearLayout.LayoutParams {
        public int column = -1;
        public int span = 1;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
                android.R.attr.layout_column, android.R.attr.layout_span});
            column = values.getInt(0, -1);
            span = Math.max(1, values.getInt(1, 1));
            values.recycle();
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, float weight) {
            super(width, height, weight);
        }

        public LayoutParams() {
            super(MATCH_PARENT, WRAP_CONTENT);
        }

        public LayoutParams(int column) {
            this();
            this.column = column;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
        }

        @Override
        protected void setBaseAttributes(TypedArray values, int widthAt, int heightAt) {
            width = values.getLayoutDimension(widthAt, MATCH_PARENT);
            height = values.getLayoutDimension(heightAt, WRAP_CONTENT);
        }
    }

    int[] widths;

    public TableRow(Context context) {
        this(context, null);
    }

    public TableRow(Context context, AttributeSet attributes) {
        super(context, attributes);
    }

    /** The first column of each view. */
    int columnOf(int index) {
        int column = 0;
        for (int i = 0; i <= index; i++) {
            LayoutParams params = (LayoutParams) getChildAt(i).getLayoutParams();
            if (params.column > column) {
                column = params.column;
            }
            if (i < index) {
                column += params.span;
            }
        }
        return column;
    }

    public View getVirtualChildAt(int column) {
        for (int i = 0; i < getChildCount(); i++) {
            int start = columnOf(i);
            if (column >= start && column < start + ((LayoutParams) getChildAt(i).getLayoutParams()).span) {
                return getChildAt(i);
            }
        }
        return null;
    }

    public int getVirtualChildCount() {
        int count = getChildCount();
        return count == 0 ? 0 : columnOf(count - 1) + ((LayoutParams) getChildAt(count - 1).getLayoutParams()).span;
    }

    private int widthOf(int index) {
        int start = columnOf(index);
        int end = start + ((LayoutParams) getChildAt(index).getLayoutParams()).span;
        int width = 0;
        for (int i = start; i < Math.min(end, widths.length); i++) {
            width += widths[i];
        }
        return width;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        if (widths == null) {
            super.onMeasure(widthSpec, heightSpec);
            return;
        }
        int height = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int room = Math.max(0, widthOf(i) - params.leftMargin - params.rightMargin);
            child.measure(MeasureSpec.makeMeasureSpec(room, MeasureSpec.EXACTLY), getChildMeasureSpec(heightSpec,
                    getPaddingTop() + getPaddingBottom() + params.topMargin + params.bottomMargin, params.height));
            height = Math.max(height, child.getMeasuredHeight() + params.topMargin + params.bottomMargin);
        }
        int width = getPaddingLeft() + getPaddingRight();
        for (int each : widths) {
            width += each;
        }
        height = Math.max(height + getPaddingTop() + getPaddingBottom(), getSuggestedMinimumHeight());
        setMeasuredDimension(width, resolveSize(height, heightSpec));
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        if (widths == null) {
            super.onLayout(isChanged, left, top, right, bottom);
            return;
        }
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int x = getPaddingLeft();
            for (int column = 0; column < Math.min(columnOf(i), widths.length); column++) {
                x += widths[column];
            }
            int width = widthOf(i);
            x = isRtl ? right - left - x - width : x;
            int side = (params.gravity < 0 ? getGravity() : params.gravity) & 0x70;
            int room = bottom - top - getPaddingTop() - getPaddingBottom();
            int y = getPaddingTop() + params.topMargin;
            if (side == 0x10) {
                y = getPaddingTop() + (room - child.getMeasuredHeight()) / 2;
            } else if (side == 0x50) {
                y = getPaddingTop() + room - child.getMeasuredHeight() - params.bottomMargin;
            }
            x += params.leftMargin;
            child.layout(x, y, x + child.getMeasuredWidth(), y + child.getMeasuredHeight());
        }
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected LinearLayout.LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams();
    }

    @Override
    protected LinearLayout.LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        return new LayoutParams(params);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }
}
