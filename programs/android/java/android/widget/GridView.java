package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.Gravity;

public class GridView extends AbsListView {
    public static final int AUTO_FIT = -1;
    public static final int NO_STRETCH = 0;
    public static final int STRETCH_COLUMN_WIDTH = 2;
    public static final int STRETCH_SPACING = 1;
    public static final int STRETCH_SPACING_UNIFORM = 3;
    private int wantedColumns = AUTO_FIT;
    private int wantedWidth = -1;
    private int across;
    private int down;
    private int stretch = STRETCH_COLUMN_WIDTH;
    private int gravity = Gravity.START;
    private int count = 1;
    private int width;
    private int spacing;
    private int start;

    public GridView(Context context) {
        this(context, null);
    }

    public GridView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.gridViewStyle);
    }

    public GridView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public GridView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.horizontalSpacing,
            android.R.attr.verticalSpacing, android.R.attr.stretchMode, android.R.attr.columnWidth,
            android.R.attr.numColumns, android.R.attr.gravity}, fromTheme, style);
        across = values.getDimensionPixelOffset(0, 0);
        down = values.getDimensionPixelOffset(1, 0);
        stretch = values.getInt(2, STRETCH_COLUMN_WIDTH);
        wantedWidth = values.getDimensionPixelOffset(3, -1);
        wantedColumns = values.getInt(4, 1);
        gravity = values.getInt(5, gravity);
        values.recycle();
    }

    /** Works out how many columns there are and how wide they are. */
    private void divide(int room) {
        int spaces = across;
        int wide = wantedWidth > 0 ? wantedWidth : room;
        count = wantedColumns == AUTO_FIT ? wantedWidth > 0 ? (room + spaces) / (wide + spaces) : 2 : wantedColumns;
        count = Math.max(1, count);
        if (wantedColumns != AUTO_FIT && wantedWidth <= 0) {
            wide = 0;
        }
        int rest = room - count * wide - (count - 1) * spaces;
        width = wide;
        spacing = spaces;
        start = 0;
        if (stretch == STRETCH_COLUMN_WIDTH || width == 0) {
            width += rest / count;
        } else if (stretch == STRETCH_SPACING && count > 1) {
            spacing += rest / (count - 1);
        } else if (stretch == STRETCH_SPACING) {
            spacing += rest;
        } else if (stretch == STRETCH_SPACING_UNIFORM) {
            spacing += rest / (count + 1);
            start = rest / (count + 1);
        }
        width = Math.max(0, width);
    }

    @Override
    int widthOfColumn(int room) {
        divide(room);
        return width;
    }

    @Override
    protected void onSizeChanged(int width, int height, int oldWidth, int oldHeight) {
        super.onSizeChanged(width, height, oldWidth, oldHeight);
        divide(width - getPaddingLeft() - getPaddingRight());
    }

    @Override
    protected void layoutChildren() {
        divide(getWidth() - getPaddingLeft() - getPaddingRight());
        super.layoutChildren();
    }

    @Override
    int columns() {
        return count;
    }

    @Override
    int gap() {
        return down;
    }

    @Override
    int columnWidth() {
        return width;
    }

    @Override
    int columnX(int column) {
        int x = start + column * (width + spacing);
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getWidth() - getPaddingRight() - x - width
                : getPaddingLeft() + x;
    }

    public void setNumColumns(int count) {
        wantedColumns = count;
        invalidateViews();
    }

    public int getNumColumns() {
        return count;
    }

    public void setColumnWidth(int width) {
        wantedWidth = width;
        invalidateViews();
    }

    public int getColumnWidth() {
        return width;
    }

    public int getRequestedColumnWidth() {
        return wantedWidth;
    }

    public void setHorizontalSpacing(int space) {
        across = space;
        invalidateViews();
    }

    public int getHorizontalSpacing() {
        return spacing;
    }

    public int getRequestedHorizontalSpacing() {
        return across;
    }

    public void setVerticalSpacing(int space) {
        down = space;
        invalidateViews();
    }

    public int getVerticalSpacing() {
        return down;
    }

    public void setStretchMode(int mode) {
        stretch = mode;
        invalidateViews();
    }

    public int getStretchMode() {
        return stretch;
    }

    public void setGravity(int gravity) {
        this.gravity = gravity;
    }

    public int getGravity() {
        return gravity;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return GridView.class.getName();
    }
}
