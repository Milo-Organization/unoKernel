package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import java.util.Arrays;

/** Puts its views into rows and columns, and a view can take several of them. */
public class GridLayout extends ViewGroup {
    public static final int ALIGN_BOUNDS = 0;
    public static final int ALIGN_MARGINS = 1;
    public static final int HORIZONTAL = 0;
    public static final int UNDEFINED = -2147483648;
    public static final int VERTICAL = 1;

    /** How a view is placed inside its cells. */
    public abstract static class Alignment {
        private final int side;

        Alignment(int side) {
            this.side = side;
        }
    }

    private static final class Side extends Alignment {
        private final String name;

        Side(int side, String name) {
            super(side);
            this.name = name;
        }

        @Override
        public String toString() {
            return "Alignment:" + name;
        }
    }

    private static final int AT_START = 0;
    private static final int AT_CENTER = 1;
    private static final int AT_END = 2;
    private static final int AT_FILL = 3;
    private static final int AT_BASELINE = 4;
    private static final Alignment UNSET = new Side(AT_START, "UNDEFINED");
    public static final Alignment TOP = new Side(AT_START, "LEADING");
    public static final Alignment BOTTOM = new Side(AT_END, "TRAILING");
    public static final Alignment START = TOP;
    public static final Alignment END = BOTTOM;
    public static final Alignment LEFT = new Side(AT_START, "L");
    public static final Alignment RIGHT = new Side(AT_END, "R");
    public static final Alignment CENTER = new Side(AT_CENTER, "CENTER");
    public static final Alignment BASELINE = new Side(AT_BASELINE, "BASELINE");
    public static final Alignment FILL = new Side(AT_FILL, "FILL");

    /** Which rows or columns a view takes. */
    public static class Spec {
        final int start;
        final int size;
        final Alignment alignment;
        final float weight;

        Spec(int start, int size, Alignment alignment, float weight) {
            this.start = start;
            this.size = size;
            this.alignment = alignment;
            this.weight = weight;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Spec && ((Spec) other).start == start && ((Spec) other).size == size
                    && ((Spec) other).alignment == alignment;
        }

        @Override
        public int hashCode() {
            return start * 31 + size;
        }
    }

    public static Spec spec(int start, int size, Alignment alignment, float weight) {
        return new Spec(start, size, alignment, weight);
    }

    public static Spec spec(int start, Alignment alignment, float weight) {
        return spec(start, 1, alignment, weight);
    }

    public static Spec spec(int start, int size, float weight) {
        return spec(start, size, UNSET, weight);
    }

    public static Spec spec(int start, float weight) {
        return spec(start, 1, weight);
    }

    public static Spec spec(int start, int size, Alignment alignment) {
        return spec(start, size, alignment, 0);
    }

    public static Spec spec(int start, Alignment alignment) {
        return spec(start, 1, alignment);
    }

    public static Spec spec(int start, int size) {
        return spec(start, size, UNSET);
    }

    public static Spec spec(int start) {
        return spec(start, 1);
    }

    public static class LayoutParams extends MarginLayoutParams {
        public Spec rowSpec;
        public Spec columnSpec;
        private int row;
        private int column;

        public LayoutParams(Spec row, Spec column) {
            super(WRAP_CONTENT, WRAP_CONTENT);
            rowSpec = row;
            columnSpec = column;
        }

        public LayoutParams() {
            this(spec(UNDEFINED), spec(UNDEFINED));
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
            rowSpec = spec(UNDEFINED);
            columnSpec = spec(UNDEFINED);
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
            rowSpec = spec(UNDEFINED);
            columnSpec = spec(UNDEFINED);
        }

        public LayoutParams(LayoutParams other) {
            super((MarginLayoutParams) other);
            rowSpec = other.rowSpec;
            columnSpec = other.columnSpec;
        }

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
            TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.layout_row,
                android.R.attr.layout_rowSpan, android.R.attr.layout_rowWeight, android.R.attr.layout_column,
                android.R.attr.layout_columnSpan, android.R.attr.layout_columnWeight,
                android.R.attr.layout_gravity});
            int gravity = values.getInt(6, 0);
            rowSpec = spec(values.getInt(0, UNDEFINED), values.getInt(1, 1), alignment(gravity, false), values
                    .getFloat(2, 0));
            columnSpec = spec(values.getInt(3, UNDEFINED), values.getInt(4, 1), alignment(gravity, true), values
                    .getFloat(5, 0));
            values.recycle();
        }

        public void setGravity(int gravity) {
            rowSpec = spec(rowSpec.start, rowSpec.size, alignment(gravity, false), rowSpec.weight);
            columnSpec = spec(columnSpec.start, columnSpec.size, alignment(gravity, true), columnSpec.weight);
        }

        @Override
        protected void setBaseAttributes(TypedArray values, int widthAt, int heightAt) {
            width = values.getLayoutDimension(widthAt, WRAP_CONTENT);
            height = values.getLayoutDimension(heightAt, WRAP_CONTENT);
        }
    }

    private static Alignment alignment(int gravity, boolean isAcross) {
        int side = isAcross ? gravity & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK : gravity
                & Gravity.VERTICAL_GRAVITY_MASK;
        if (isAcross) {
            switch (side) {
                case Gravity.LEFT:
                    return LEFT;
                case Gravity.RIGHT:
                    return RIGHT;
                case Gravity.START:
                    return START;
                case Gravity.END:
                    return END;
                case Gravity.CENTER_HORIZONTAL:
                    return CENTER;
                case Gravity.FILL_HORIZONTAL:
                    return FILL;
                default:
                    return UNSET;
            }
        }
        return side == Gravity.TOP ? TOP : side == Gravity.BOTTOM ? BOTTOM : side == Gravity.CENTER_VERTICAL ? CENTER
                : side == Gravity.FILL_VERTICAL ? FILL : UNSET;
    }

    private int orientation;
    private int rows = UNDEFINED;
    private int columns = UNDEFINED;
    private boolean usesMargins;
    private int alignmentMode = ALIGN_MARGINS;
    private boolean keepsRowOrder = true;
    private boolean keepsColumnOrder = true;
    private int[] widths = new int[0];
    private int[] heights = new int[0];

    public GridLayout(Context context) {
        this(context, null);
    }

    public GridLayout(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public GridLayout(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public GridLayout(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.orientation,
            android.R.attr.rowCount, android.R.attr.columnCount, android.R.attr.useDefaultMargins,
            android.R.attr.alignmentMode, android.R.attr.rowOrderPreserved, android.R.attr.columnOrderPreserved},
                fromTheme, style);
        orientation = values.getInt(0, HORIZONTAL);
        rows = values.getInt(1, UNDEFINED);
        columns = values.getInt(2, UNDEFINED);
        usesMargins = values.getBoolean(3, false);
        alignmentMode = values.getInt(4, ALIGN_MARGINS);
        values.recycle();
    }

    public int getOrientation() {
        return orientation;
    }

    public void setOrientation(int orientation) {
        this.orientation = orientation;
        requestLayout();
    }

    public int getRowCount() {
        assign();
        return heights.length;
    }

    public void setRowCount(int count) {
        rows = count;
        requestLayout();
    }

    public int getColumnCount() {
        assign();
        return widths.length;
    }

    public void setColumnCount(int count) {
        columns = count;
        requestLayout();
    }

    public boolean getUseDefaultMargins() {
        return usesMargins;
    }

    public void setUseDefaultMargins(boolean isOn) {
        usesMargins = isOn;
        requestLayout();
    }

    public int getAlignmentMode() {
        return alignmentMode;
    }

    public void setAlignmentMode(int mode) {
        alignmentMode = mode;
        requestLayout();
    }

    public boolean isRowOrderPreserved() {
        return keepsRowOrder;
    }

    public void setRowOrderPreserved(boolean isOn) {
        keepsRowOrder = isOn;
    }

    public boolean isColumnOrderPreserved() {
        return keepsColumnOrder;
    }

    public void setColumnOrderPreserved(boolean isOn) {
        keepsColumnOrder = isOn;
    }

    /** Gives a cell to each view that has none, one after the other. */
    private void assign() {
        boolean isAcross = orientation == HORIZONTAL;
        int limit = isAcross ? columns : rows;
        int most = 0;
        int mostOther = 0;
        int main = 0;
        int other = 0;
        int[] filled = new int[limit > 0 ? limit : 64];
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            Spec mainSpec = isAcross ? params.columnSpec : params.rowSpec;
            Spec otherSpec = isAcross ? params.rowSpec : params.columnSpec;
            int size = limit > 0 ? Math.min(mainSpec.size, limit) : mainSpec.size;
            if (otherSpec.start != UNDEFINED) {
                other = otherSpec.start;
            }
            if (mainSpec.start != UNDEFINED) {
                if (limit <= 0 || mainSpec.start < main && otherSpec.start == UNDEFINED) {
                    other += mainSpec.start < main && otherSpec.start == UNDEFINED ? 1 : 0;
                }
                main = mainSpec.start;
            } else if (limit > 0 || filled.length > 0) {
                int tries = 0;
                while (!isFree(filled, other, main, size) && tries++ < 10000) {
                    if (otherSpec.start != UNDEFINED) {
                        main++;
                    } else if (main + size < filled.length) {
                        main++;
                    } else {
                        main = 0;
                        other++;
                    }
                }
            }
            for (int at = main; at < Math.min(filled.length, main + size); at++) {
                filled[at] = Math.max(filled[at], other + otherSpec.size);
            }
            params.row = isAcross ? other : main;
            params.column = isAcross ? main : other;
            most = Math.max(most, main + size);
            mostOther = Math.max(mostOther, other + otherSpec.size);
            main += size;
        }
        int columnCount = Math.max(isAcross ? most : mostOther, Math.max(0, columns));
        int rowCount = Math.max(isAcross ? mostOther : most, Math.max(0, rows));
        if (widths.length != columnCount) {
            widths = new int[columnCount];
        }
        if (heights.length != rowCount) {
            heights = new int[rowCount];
        }
    }

    private static boolean isFree(int[] filled, int other, int main, int size) {
        if (main + size > filled.length) {
            return main >= filled.length;
        }
        for (int at = main; at < main + size; at++) {
            if (filled[at] > other) {
                return false;
            }
        }
        return true;
    }

    private void measureCells(boolean isAcross, int[] sizes) {
        Arrays.fill(sizes, 0);
        for (int pass = 0; pass < 2; pass++) {
            for (int i = 0; i < getChildCount(); i++) {
                View child = getChildAt(i);
                if (child.getVisibility() == GONE) {
                    continue;
                }
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                Spec spec = isAcross ? params.columnSpec : params.rowSpec;
                int start = isAcross ? params.column : params.row;
                int end = Math.min(sizes.length, start + spec.size);
                if (spec.size > 1 != (pass == 1) || end <= start) {
                    continue;
                }
                int need = isAcross ? child.getMeasuredWidth() + params.leftMargin + params.rightMargin : child
                        .getMeasuredHeight() + params.topMargin + params.bottomMargin;
                int have = 0;
                for (int at = start; at < end; at++) {
                    have += sizes[at];
                }
                for (int at = start; have < need && at < end; at++) {
                    int share = (need - have) / (end - at);
                    sizes[at] += share;
                    have += share;
                }
            }
        }
    }

    /** Shares room that is left between the rows or columns with a weight. */
    private void share(boolean isAcross, int[] sizes, int room) {
        int rest = room;
        for (int size : sizes) {
            rest -= size;
        }
        float[] weights = new float[sizes.length];
        float sum = 0;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            Spec spec = isAcross ? params.columnSpec : params.rowSpec;
            int start = isAcross ? params.column : params.row;
            for (int at = start; child.getVisibility() != GONE && at < Math.min(sizes.length, start + spec.size); at++) {
                weights[at] = Math.max(weights[at], spec.weight / spec.size);
            }
        }
        for (float weight : weights) {
            sum += weight;
        }
        if (sum <= 0 || rest <= 0) {
            return;
        }
        for (int i = 0; i < sizes.length; i++) {
            if (weights[i] > 0) {
                int share = Math.round(rest * weights[i] / sum);
                sizes[i] += share;
                rest -= share;
                sum -= weights[i];
            }
        }
    }

    private static int sum(int[] sizes, int start, int end) {
        int result = 0;
        for (int at = start; at < Math.min(end, sizes.length); at++) {
            result += sizes[at];
        }
        return result;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        assign();
        int besides = getPaddingLeft() + getPaddingRight();
        int around = getPaddingTop() + getPaddingBottom();
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() != GONE) {
                LayoutParams params = (LayoutParams) child.getLayoutParams();
                child.measure(childSpec(widthSpec, besides + params.leftMargin + params.rightMargin, params.width,
                        params.columnSpec.weight > 0), childSpec(heightSpec, around + params.topMargin
                        + params.bottomMargin, params.height, params.rowSpec.weight > 0));
            }
        }
        measureCells(true, widths);
        if (MeasureSpec.getMode(widthSpec) != MeasureSpec.UNSPECIFIED) {
            share(true, widths, MeasureSpec.getSize(widthSpec) - besides);
        }
        fill(true);
        measureCells(false, heights);
        if (MeasureSpec.getMode(heightSpec) != MeasureSpec.UNSPECIFIED) {
            share(false, heights, MeasureSpec.getSize(heightSpec) - around);
        }
        fill(false);
        int width = Math.max(sum(widths, 0, widths.length) + besides, getSuggestedMinimumWidth());
        int height = Math.max(sum(heights, 0, heights.length) + around, getSuggestedMinimumHeight());
        setMeasuredDimension(resolveSizeAndState(width, widthSpec, 0), resolveSizeAndState(height, heightSpec, 0));
    }

    private static int childSpec(int spec, int used, int size, boolean hasWeight) {
        if (size == 0 && hasWeight) {
            return MeasureSpec.makeMeasureSpec(0, MeasureSpec.EXACTLY);
        }
        return getChildMeasureSpec(spec, used, size == LayoutParams.MATCH_PARENT ? LayoutParams.WRAP_CONTENT : size);
    }

    /** Views that fill their cells are measured again with that size. */
    private void fill(boolean isAcross) {
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            Spec spec = isAcross ? params.columnSpec : params.rowSpec;
            int wanted = isAcross ? params.width : params.height;
            boolean fills = spec.alignment == FILL || wanted == LayoutParams.MATCH_PARENT || wanted == 0
                    && spec.weight > 0 || spec.weight > 0 && spec.alignment == UNSET;
            if (!fills) {
                continue;
            }
            int start = isAcross ? params.column : params.row;
            int room = sum(isAcross ? widths : heights, start, start + spec.size);
            room -= isAcross ? params.leftMargin + params.rightMargin : params.topMargin + params.bottomMargin;
            int exact = MeasureSpec.makeMeasureSpec(Math.max(0, room), MeasureSpec.EXACTLY);
            if (isAcross) {
                int height = params.height > 0 ? MeasureSpec.makeMeasureSpec(params.height, MeasureSpec.EXACTLY)
                        : MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
                child.measure(exact, params.height == 0 && params.rowSpec.weight > 0 ? MeasureSpec.makeMeasureSpec(0,
                        MeasureSpec.EXACTLY) : height);
            } else {
                child.measure(MeasureSpec.makeMeasureSpec(child.getMeasuredWidth(), MeasureSpec.EXACTLY), exact);
            }
        }
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int width = right - left;
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() == GONE) {
                continue;
            }
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int cellX = sum(widths, 0, params.column);
            int cellWidth = sum(widths, params.column, params.column + params.columnSpec.size);
            int cellY = getPaddingTop() + sum(heights, 0, params.row);
            int cellHeight = sum(heights, params.row, params.row + params.rowSpec.size);
            boolean isAtEnd = params.columnSpec.alignment.side == AT_END;
            boolean isAbsolute = params.columnSpec.alignment == LEFT || params.columnSpec.alignment == RIGHT;
            int side = params.columnSpec.alignment.side == AT_CENTER ? AT_CENTER : isRtl && !isAbsolute != isAtEnd
                    ? AT_END : AT_START;
            cellX = isRtl ? width - getPaddingRight() - cellX - cellWidth : getPaddingLeft() + cellX;
            int x = place(side, cellX, cellWidth, child.getMeasuredWidth(), params.leftMargin, params.rightMargin);
            int y = place(params.rowSpec.alignment.side, cellY, cellHeight, child.getMeasuredHeight(),
                    params.topMargin, params.bottomMargin);
            child.layout(x, y, x + child.getMeasuredWidth(), y + child.getMeasuredHeight());
        }
    }

    private static int place(int side, int start, int room, int size, int before, int after) {
        if (side == AT_CENTER) {
            return start + before + (room - before - after - size) / 2;
        }
        return side == AT_END ? start + room - after - size : start + before;
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams();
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
    public CharSequence getAccessibilityClassName() {
        return GridLayout.class.getName();
    }
}
