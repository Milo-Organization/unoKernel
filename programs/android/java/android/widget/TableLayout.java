package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

/** Rows whose columns are equally wide. */
public class TableLayout extends LinearLayout {
    public static class LayoutParams extends LinearLayout.LayoutParams {
        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
        }

        public LayoutParams(int width, int height) {
            super(MATCH_PARENT, height);
        }

        public LayoutParams(int width, int height, float weight) {
            super(MATCH_PARENT, height, weight);
        }

        public LayoutParams() {
            super(MATCH_PARENT, WRAP_CONTENT);
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
            width = MATCH_PARENT;
        }

        public LayoutParams(MarginLayoutParams other) {
            super(other);
            width = MATCH_PARENT;
        }

        @Override
        protected void setBaseAttributes(TypedArray values, int widthAt, int heightAt) {
            width = MATCH_PARENT;
            height = values.getLayoutDimension(heightAt, WRAP_CONTENT);
        }
    }

    private static final int STRETCH = 0;
    private static final int SHRINK = 1;
    private static final int HIDE = 2;
    private final boolean[] all = new boolean[3];
    private final java.util.BitSet[] some = {new java.util.BitSet(), new java.util.BitSet(),
        new java.util.BitSet()};

    public TableLayout(Context context) {
        this(context, null);
    }

    public TableLayout(Context context, AttributeSet attributes) {
        super(context, attributes);
        setOrientation(VERTICAL);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.stretchColumns,
            android.R.attr.shrinkColumns, android.R.attr.collapseColumns});
        for (int kind = 0; kind < 3; kind++) {
            String text = values.getString(kind);
            if (text == null) {
                continue;
            }
            for (String each : text.split(",")) {
                if (each.trim().equals("*")) {
                    all[kind] = true;
                } else {
                    try {
                        some[kind].set(Integer.parseInt(each.trim()));
                    } catch (NumberFormatException error) {
                        // Other texts are ignored.
                        continue;
                    }
                }
            }
        }
        values.recycle();
    }

    private boolean is(int kind, int column) {
        return all[kind] || some[kind].get(column);
    }

    private void set(int kind, int column, boolean isOn) {
        some[kind].set(column, isOn);
        requestLayout();
    }

    public void setStretchAllColumns(boolean isOn) {
        all[STRETCH] = isOn;
        requestLayout();
    }

    public boolean isStretchAllColumns() {
        return all[STRETCH];
    }

    public void setShrinkAllColumns(boolean isOn) {
        all[SHRINK] = isOn;
        requestLayout();
    }

    public boolean isShrinkAllColumns() {
        return all[SHRINK];
    }

    public void setColumnStretchable(int column, boolean isOn) {
        set(STRETCH, column, isOn);
    }

    public boolean isColumnStretchable(int column) {
        return is(STRETCH, column);
    }

    public void setColumnShrinkable(int column, boolean isOn) {
        set(SHRINK, column, isOn);
    }

    public boolean isColumnShrinkable(int column) {
        return is(SHRINK, column);
    }

    public void setColumnCollapsed(int column, boolean isOn) {
        set(HIDE, column, isOn);
    }

    public boolean isColumnCollapsed(int column) {
        return is(HIDE, column);
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        int count = 0;
        for (int i = 0; i < getChildCount(); i++) {
            if (getChildAt(i) instanceof TableRow) {
                count = Math.max(count, ((TableRow) getChildAt(i)).getVirtualChildCount());
            }
        }
        int[] widths = new int[count];
        int loose = MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED);
        int besides = getPaddingLeft() + getPaddingRight();
        for (int pass = 0; pass < 2; pass++) {
            for (int i = 0; i < getChildCount(); i++) {
                if (!(getChildAt(i) instanceof TableRow) || getChildAt(i).getVisibility() == GONE) {
                    continue;
                }
                TableRow row = (TableRow) getChildAt(i);
                besides = Math.max(besides, getPaddingLeft() + getPaddingRight() + row.getPaddingLeft() + row
                        .getPaddingRight());
                for (int c = 0; c < row.getChildCount(); c++) {
                    View cell = row.getChildAt(c);
                    TableRow.LayoutParams params = (TableRow.LayoutParams) cell.getLayoutParams();
                    if (cell.getVisibility() == GONE || params.span > 1 != (pass == 1)) {
                        continue;
                    }
                    int spec = params.width >= 0 ? MeasureSpec.makeMeasureSpec(params.width, MeasureSpec.EXACTLY)
                            : loose;
                    cell.measure(spec, loose);
                    int need = cell.getMeasuredWidth() + params.leftMargin + params.rightMargin;
                    int start = row.columnOf(c);
                    int have = 0;
                    for (int at = start; at < start + params.span; at++) {
                        have += widths[at];
                    }
                    for (int at = start; have < need && at < start + params.span; at++) {
                        int share = (need - have) / (start + params.span - at);
                        widths[at] += share;
                        have += share;
                    }
                }
            }
        }
        int sum = 0;
        for (int column = 0; column < count; column++) {
            widths[column] = is(HIDE, column) ? 0 : widths[column];
            sum += widths[column];
        }
        if (MeasureSpec.getMode(widthSpec) != MeasureSpec.UNSPECIFIED) {
            int rest = MeasureSpec.getSize(widthSpec) - besides - sum;
            if (rest < 0 || MeasureSpec.getMode(widthSpec) == MeasureSpec.EXACTLY || rest > 0 && hasAny(STRETCH,
                    count)) {
                spread(widths, rest, rest < 0 ? SHRINK : STRETCH);
            }
        }
        for (int i = 0; i < getChildCount(); i++) {
            if (getChildAt(i) instanceof TableRow) {
                ((TableRow) getChildAt(i)).widths = widths;
                getChildAt(i).forceLayout();
            }
        }
        super.onMeasure(widthSpec, heightSpec);
    }

    private boolean hasAny(int kind, int count) {
        return all[kind] && count > 0 || !some[kind].isEmpty();
    }

    private void spread(int[] widths, int amount, int kind) {
        int rest = amount;
        for (int tries = 0; tries < widths.length && rest != 0; tries++) {
            int able = 0;
            for (int column = 0; column < widths.length; column++) {
                able += is(kind, column) && !is(HIDE, column) && (rest > 0 || widths[column] > 0) ? 1 : 0;
            }
            if (able == 0) {
                return;
            }
            for (int column = 0; column < widths.length && able > 0; column++) {
                if (is(kind, column) && !is(HIDE, column) && (rest > 0 || widths[column] > 0)) {
                    int share = Math.max(-widths[column], rest / able--);
                    widths[column] += share;
                    rest -= share;
                }
            }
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
