package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.os.Parcelable;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

/** Shows the one of its things that is selected. */
public abstract class AbsSpinner extends AdapterView<SpinnerAdapter> {
    /** What stays when the screen is built anew. */
    static class SavedState extends BaseSavedState {
        int position;

        SavedState(Parcelable above) {
            super(above);
        }
    }

    SpinnerAdapter adapter;
    private Watcher watcher;
    private boolean isOld = true;
    View shown;

    public AbsSpinner(Context context) {
        this(context, null);
    }

    public AbsSpinner(Context context, AttributeSet attributes) {
        this(context, attributes, 0);
    }

    public AbsSpinner(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public AbsSpinner(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        setFocusable(true);
        setWillNotDraw(false);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.entries}, fromTheme,
                style);
        CharSequence[] entries = values.getTextArray(0);
        values.recycle();
        if (entries != null) {
            ArrayAdapter<CharSequence> made = new ArrayAdapter<>(context, android.R.layout.simple_spinner_item,
                    entries);
            made.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
            setAdapter(made);
        }
    }

    @Override
    public SpinnerAdapter getAdapter() {
        return adapter;
    }

    @Override
    public void setAdapter(SpinnerAdapter next) {
        if (adapter != null) {
            adapter.unregisterDataSetObserver(watcher);
        }
        adapter = next;
        removeAllViewsInLayout();
        shown = null;
        selected = next != null && next.getCount() > 0 ? 0 : INVALID_POSITION;
        if (next != null) {
            watcher = new Watcher();
            next.registerDataSetObserver(watcher);
        }
        isOld = true;
        checkEmpty();
        requestLayout();
        checkSelection();
    }

    @Override
    void dataChanged() {
        int count = getCount();
        selected = count == 0 ? INVALID_POSITION : Math.max(0, Math.min(selected, count - 1));
        isOld = true;
        super.dataChanged();
        checkSelection();
    }

    @Override
    public void setSelection(int position) {
        int next = position < 0 || position >= getCount() ? INVALID_POSITION : position;
        if (next != selected) {
            selected = next;
            isOld = true;
            requestLayout();
            invalidate();
            checkSelection();
        }
    }

    public void setSelection(int position, boolean isAnimated) {
        setSelection(position);
    }

    @Override
    public View getSelectedView() {
        return shown;
    }

    void refresh() {
        if (!isOld) {
            return;
        }
        isOld = false;
        View old = shown;
        removeAllViewsInLayout();
        shown = null;
        if (adapter != null && selected >= 0 && selected < adapter.getCount()) {
            View reused = adapter.getViewTypeCount() == 1 ? old : null;
            shown = adapter.getView(selected, reused, this);
            LayoutParams params = shown.getLayoutParams();
            addViewInLayout(shown, 0, params == null ? generateDefaultLayoutParams() : params, true);
            shown.setSelected(hasFocus());
            shown.setEnabled(isEnabled());
        }
        first = Math.max(0, selected);
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        refresh();
        int width = getPaddingLeft() + getPaddingRight();
        int height = getPaddingTop() + getPaddingBottom();
        if (shown != null) {
            measureChild(shown, widthSpec, heightSpec);
            width += shown.getMeasuredWidth();
            height += shown.getMeasuredHeight();
        }
        setMeasuredDimension(resolveSizeAndState(Math.max(width, getSuggestedMinimumWidth()), widthSpec, 0),
                resolveSizeAndState(Math.max(height, getSuggestedMinimumHeight()), heightSpec, 0));
    }

    public int pointToPosition(int x, int y) {
        return shown != null && x >= shown.getLeft() && x < shown.getRight() && y >= shown.getTop() && y < shown
                .getBottom() ? selected : INVALID_POSITION;
    }

    @Override
    protected ViewGroup.LayoutParams generateDefaultLayoutParams() {
        return new ViewGroup.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT);
    }

    @Override
    public Parcelable onSaveInstanceState() {
        SavedState state = new SavedState(super.onSaveInstanceState());
        state.position = selected;
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        SavedState state = (SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        if (state.position >= 0) {
            setSelection(state.position);
        }
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return AbsSpinner.class.getName();
    }
}
