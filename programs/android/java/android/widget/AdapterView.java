package android.widget;

import android.content.Context;
import android.database.DataSetObserver;
import android.util.AttributeSet;
import android.view.ContextMenu;
import android.view.SoundEffectConstants;
import android.view.View;
import android.view.ViewGroup;

/** Shows the views that an adapter makes. */
public abstract class AdapterView<T extends Adapter> extends ViewGroup {
    public static final int INVALID_POSITION = -1;
    public static final long INVALID_ROW_ID = Long.MIN_VALUE;
    public static final int ITEM_VIEW_TYPE_IGNORE = -1;
    public static final int ITEM_VIEW_TYPE_HEADER_OR_FOOTER = -2;

    public interface OnItemClickListener {
        void onItemClick(AdapterView<?> parent, View view, int position, long id);
    }

    public interface OnItemLongClickListener {
        boolean onItemLongClick(AdapterView<?> parent, View view, int position, long id);
    }

    public interface OnItemSelectedListener {
        void onItemSelected(AdapterView<?> parent, View view, int position, long id);

        void onNothingSelected(AdapterView<?> parent);
    }

    public static class AdapterContextMenuInfo implements ContextMenu.ContextMenuInfo {
        public View targetView;
        public int position;
        public long id;

        public AdapterContextMenuInfo(View view, int position, long id) {
            targetView = view;
            this.position = position;
            this.id = id;
        }
    }

    /** Hears that the things of the adapter changed. */
    final class Watcher extends DataSetObserver {
        @Override
        public void onChanged() {
            dataChanged();
        }

        @Override
        public void onInvalidated() {
            dataChanged();
        }
    }

    int first;
    int selected = INVALID_POSITION;
    private int toldSelected = INVALID_POSITION;
    private long toldId = INVALID_ROW_ID;
    private View empty;
    private OnItemClickListener onClick;
    private OnItemLongClickListener onLongClick;
    private OnItemSelectedListener onSelect;
    private boolean isTelling;

    public AdapterView(Context context) {
        this(context, null);
    }

    public AdapterView(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public AdapterView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public AdapterView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
    }

    void dataChanged() {
        checkEmpty();
        requestLayout();
        invalidate();
    }

    // ---- Listeners ----

    public void setOnItemClickListener(OnItemClickListener listener) {
        onClick = listener;
    }

    public final OnItemClickListener getOnItemClickListener() {
        return onClick;
    }

    public boolean performItemClick(View view, int position, long id) {
        if (onClick == null) {
            return false;
        }
        playSoundEffect(SoundEffectConstants.CLICK);
        onClick.onItemClick(this, view, position, id);
        return true;
    }

    public void setOnItemLongClickListener(OnItemLongClickListener listener) {
        if (!isLongClickable()) {
            setLongClickable(true);
        }
        onLongClick = listener;
    }

    public final OnItemLongClickListener getOnItemLongClickListener() {
        return onLongClick;
    }

    public void setOnItemSelectedListener(OnItemSelectedListener listener) {
        onSelect = listener;
    }

    public final OnItemSelectedListener getOnItemSelectedListener() {
        return onSelect;
    }

    /** Tells the listener if another thing is selected now. */
    void checkSelection() {
        long id = selected == INVALID_POSITION ? INVALID_ROW_ID : getItemIdAtPosition(selected);
        if (selected == toldSelected && id == toldId || isTelling) {
            return;
        }
        isTelling = true;
        post(() -> {
            isTelling = false;
            toldSelected = selected;
            toldId = selected == INVALID_POSITION ? INVALID_ROW_ID : getItemIdAtPosition(selected);
            if (onSelect == null) {
                return;
            }
            if (selected >= 0 && selected < getCount()) {
                onSelect.onItemSelected(this, getSelectedView(), selected, toldId);
            } else {
                onSelect.onNothingSelected(this);
            }
        });
    }

    // ---- Things ----

    public abstract T getAdapter();

    public abstract void setAdapter(T adapter);

    public abstract View getSelectedView();

    public abstract void setSelection(int position);

    public int getCount() {
        T adapter = getAdapter();
        return adapter == null ? 0 : adapter.getCount();
    }

    public int getSelectedItemPosition() {
        return selected;
    }

    public long getSelectedItemId() {
        return selected < 0 ? INVALID_ROW_ID : getItemIdAtPosition(selected);
    }

    public Object getSelectedItem() {
        T adapter = getAdapter();
        return adapter != null && selected >= 0 && selected < adapter.getCount() ? adapter.getItem(selected) : null;
    }

    public Object getItemAtPosition(int position) {
        T adapter = getAdapter();
        return adapter == null || position < 0 ? null : adapter.getItem(position);
    }

    public long getItemIdAtPosition(int position) {
        T adapter = getAdapter();
        return adapter == null || position < 0 || position >= adapter.getCount() ? INVALID_ROW_ID : adapter.getItemId(
                position);
    }

    public int getPositionForView(View view) {
        View child = view;
        while (child != null && child.getParent() != this) {
            child = child.getParent() instanceof View ? (View) child.getParent() : null;
        }
        int index = child == null ? -1 : indexOfChild(child);
        return index < 0 ? INVALID_POSITION : first + index;
    }

    public int getFirstVisiblePosition() {
        return first;
    }

    public int getLastVisiblePosition() {
        return first + getChildCount() - 1;
    }

    // ---- What is shown when there is nothing ----

    public void setEmptyView(View view) {
        empty = view;
        checkEmpty();
    }

    public View getEmptyView() {
        return empty;
    }

    void checkEmpty() {
        T adapter = getAdapter();
        boolean isEmpty = adapter == null || adapter.isEmpty();
        if (empty != null) {
            empty.setVisibility(isEmpty ? VISIBLE : GONE);
            setVisibility(isEmpty ? GONE : VISIBLE);
        }
    }

    // ---- Views come from the adapter only ----

    @Override
    public void addView(View child) {
        throw new UnsupportedOperationException("addView(View) is not supported in AdapterView");
    }

    @Override
    public void addView(View child, int index) {
        throw new UnsupportedOperationException("addView(View, int) is not supported in AdapterView");
    }

    @Override
    public void addView(View child, LayoutParams params) {
        throw new UnsupportedOperationException("addView(View, LayoutParams) is not supported in AdapterView");
    }

    @Override
    public void addView(View child, int index, LayoutParams params) {
        throw new UnsupportedOperationException("addView(View, int, LayoutParams) is not supported in AdapterView");
    }

    @Override
    public void removeView(View child) {
        throw new UnsupportedOperationException("removeView(View) is not supported in AdapterView");
    }

    @Override
    public void removeViewAt(int index) {
        throw new UnsupportedOperationException("removeViewAt(int) is not supported in AdapterView");
    }

    @Override
    public void removeAllViews() {
        throw new UnsupportedOperationException("removeAllViews() is not supported in AdapterView");
    }

    @Override
    public void setOnClickListener(OnClickListener listener) {
        throw new RuntimeException("Don't call setOnClickListener for an AdapterView. You probably want "
                + "setOnItemClickListener instead");
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return AdapterView.class.getName();
    }
}
