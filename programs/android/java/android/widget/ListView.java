package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.View;
import java.util.ArrayList;

public class ListView extends AbsListView {
    /** A view above or below the things of the list. */
    public class FixedViewInfo {
        public View view;
        public Object data;
        public boolean isSelectable;

        public FixedViewInfo() {
        }
    }

    private final ArrayList<FixedViewInfo> heads = new ArrayList<>();
    private final ArrayList<FixedViewInfo> feet = new ArrayList<>();
    private Drawable divider;
    private int dividerHeight;
    private boolean dividesHeads = true;
    private boolean dividesFeet = true;
    private boolean itemsCanFocus;

    public ListView(Context context) {
        this(context, null);
    }

    public ListView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.listViewStyle);
    }

    public ListView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ListView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.entries,
            android.R.attr.divider, android.R.attr.dividerHeight, android.R.attr.headerDividersEnabled,
            android.R.attr.footerDividersEnabled}, fromTheme, style);
        setDivider(values.getDrawable(1));
        if (values.hasValue(2)) {
            setDividerHeight(values.getDimensionPixelSize(2, 0));
        }
        dividesHeads = values.getBoolean(3, true);
        dividesFeet = values.getBoolean(4, true);
        CharSequence[] entries = values.getTextArray(0);
        values.recycle();
        if (entries != null) {
            setAdapter(new ArrayAdapter<>(context, android.R.layout.simple_list_item_1, entries));
        }
    }

    // ---- Views above and below ----

    @Override
    public void setAdapter(ListAdapter next) {
        boolean hasMore = !heads.isEmpty() || !feet.isEmpty();
        super.setAdapter(hasMore ? new HeaderViewListAdapter(heads, feet, next) : next);
    }

    private void wrap() {
        if (adapter != null && !(adapter instanceof HeaderViewListAdapter)) {
            super.setAdapter(new HeaderViewListAdapter(heads, feet, adapter));
        } else if (adapter != null) {
            invalidateViews();
        }
    }

    private FixedViewInfo info(View view, Object data, boolean isSelectable) {
        FixedViewInfo info = new FixedViewInfo();
        info.view = view;
        info.data = data;
        info.isSelectable = isSelectable;
        return info;
    }

    public void addHeaderView(View view, Object data, boolean isSelectable) {
        heads.add(info(view, data, isSelectable));
        wrap();
    }

    public void addHeaderView(View view) {
        addHeaderView(view, null, true);
    }

    public void addFooterView(View view, Object data, boolean isSelectable) {
        feet.add(info(view, data, isSelectable));
        wrap();
    }

    public void addFooterView(View view) {
        addFooterView(view, null, true);
    }

    private boolean remove(ArrayList<FixedViewInfo> from, View view) {
        for (int i = 0; i < from.size(); i++) {
            if (from.get(i).view == view) {
                from.remove(i);
                invalidateViews();
                return true;
            }
        }
        return false;
    }

    public boolean removeHeaderView(View view) {
        return remove(heads, view);
    }

    public boolean removeFooterView(View view) {
        return remove(feet, view);
    }

    public int getHeaderViewsCount() {
        return heads.size();
    }

    public int getFooterViewsCount() {
        return feet.size();
    }

    public void setSelectionAfterHeaderView() {
        setSelection(heads.size());
    }

    // ---- Lines between the rows ----

    public Drawable getDivider() {
        return divider;
    }

    public void setDivider(Drawable drawable) {
        divider = drawable;
        dividerHeight = drawable == null ? 0 : Math.max(0, drawable.getIntrinsicHeight());
        requestLayout();
        invalidate();
    }

    public int getDividerHeight() {
        return dividerHeight;
    }

    public void setDividerHeight(int height) {
        dividerHeight = height;
        requestLayout();
        invalidate();
    }

    public void setHeaderDividersEnabled(boolean isOn) {
        dividesHeads = isOn;
        invalidate();
    }

    public boolean areHeaderDividersEnabled() {
        return dividesHeads;
    }

    public void setFooterDividersEnabled(boolean isOn) {
        dividesFeet = isOn;
        invalidate();
    }

    public boolean areFooterDividersEnabled() {
        return dividesFeet;
    }

    public void setOverscrollHeader(Drawable drawable) {
    }

    public Drawable getOverscrollHeader() {
        return null;
    }

    public void setOverscrollFooter(Drawable drawable) {
    }

    public Drawable getOverscrollFooter() {
        return null;
    }

    @Override
    int gap() {
        return dividerHeight;
    }

    @Override
    protected void dispatchDraw(Canvas canvas) {
        if (divider != null && dividerHeight > 0) {
            int left = getPaddingLeft();
            int right = getWidth() - getPaddingRight();
            int last = getCount() - 1;
            for (int i = 0; i < getChildCount(); i++) {
                int position = first + i;
                boolean isHidden = position < heads.size() && !dividesHeads || position + 1 >= getCount() - feet.size()
                        && !dividesFeet && !feet.isEmpty();
                if (position < last && !isHidden) {
                    int y = getChildAt(i).getBottom();
                    divider.setBounds(left, y, right, y + dividerHeight);
                    divider.draw(canvas);
                }
            }
        }
        super.dispatchDraw(canvas);
    }

    public void setItemsCanFocus(boolean isOn) {
        itemsCanFocus = isOn;
        if (!isOn) {
            setDescendantFocusability(FOCUS_BLOCK_DESCENDANTS);
        } else {
            setDescendantFocusability(FOCUS_AFTER_DESCENDANTS);
        }
    }

    public boolean getItemsCanFocus() {
        return itemsCanFocus;
    }

    public int getMaxScrollAmount() {
        return getHeight() / 3;
    }

    @Deprecated
    public long[] getCheckItemIds() {
        return getCheckedItemIds();
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return ListView.class.getName();
    }
}
