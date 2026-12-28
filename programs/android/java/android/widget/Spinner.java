package android.widget;

import android.app.AlertDialog;
import android.content.Context;
import android.content.DialogInterface;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.database.DataSetObserver;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;

/** Lets the user choose one of some things, from a list that opens on a click. */
public class Spinner extends AbsSpinner implements DialogInterface.OnClickListener {
    public static final int MODE_DIALOG = 0;
    public static final int MODE_DROPDOWN = 1;

    /** Gives a list the views for the drop-down list. */
    private static final class DropDown implements ListAdapter {
        private final SpinnerAdapter inner;

        DropDown(SpinnerAdapter inner) {
            this.inner = inner;
        }

        @Override
        public void registerDataSetObserver(DataSetObserver observer) {
            inner.registerDataSetObserver(observer);
        }

        @Override
        public void unregisterDataSetObserver(DataSetObserver observer) {
            inner.unregisterDataSetObserver(observer);
        }

        @Override
        public int getCount() {
            return inner.getCount();
        }

        @Override
        public Object getItem(int position) {
            return inner.getItem(position);
        }

        @Override
        public long getItemId(int position) {
            return inner.getItemId(position);
        }

        @Override
        public boolean hasStableIds() {
            return inner.hasStableIds();
        }

        @Override
        public View getView(int position, View old, ViewGroup parent) {
            return inner.getDropDownView(position, old, parent);
        }

        @Override
        public int getItemViewType(int position) {
            return 0;
        }

        @Override
        public int getViewTypeCount() {
            return 1;
        }

        @Override
        public boolean isEmpty() {
            return inner.isEmpty();
        }

        @Override
        public boolean areAllItemsEnabled() {
            return !(inner instanceof ListAdapter) || ((ListAdapter) inner).areAllItemsEnabled();
        }

        @Override
        public boolean isEnabled(int position) {
            return !(inner instanceof ListAdapter) || ((ListAdapter) inner).isEnabled(position);
        }
    }

    private final Context popupContext;
    private final int mode;
    private ListPopupWindow popup;
    private AlertDialog dialog;
    private Drawable background;
    private CharSequence prompt;
    private int dropDownWidth = ViewGroup.LayoutParams.WRAP_CONTENT;
    private int x;
    private int y;
    private int gravity = Gravity.START | Gravity.CENTER_VERTICAL;

    public Spinner(Context context) {
        this(context, null);
    }

    public Spinner(Context context, int mode) {
        this(context, null, android.R.attr.spinnerStyle, mode);
    }

    public Spinner(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.spinnerStyle);
    }

    public Spinner(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0, -1);
    }

    public Spinner(Context context, AttributeSet attributes, int fromTheme, int mode) {
        this(context, attributes, fromTheme, 0, mode);
    }

    public Spinner(Context context, AttributeSet attributes, int fromTheme, int style, int mode) {
        this(context, attributes, fromTheme, style, mode, null);
    }

    public Spinner(Context context, AttributeSet attributes, int fromTheme, int style, int mode,
            Resources.Theme popupTheme) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.popupTheme,
            android.R.attr.spinnerMode, android.R.attr.popupBackground, android.R.attr.prompt,
            android.R.attr.dropDownWidth, android.R.attr.gravity, android.R.attr.dropDownHorizontalOffset,
            android.R.attr.dropDownVerticalOffset}, fromTheme, style);
        int theme = values.getResourceId(0, 0);
        popupContext = popupTheme != null ? new ContextThemeWrapper(context, popupTheme) : theme != 0
                ? new ContextThemeWrapper(context, theme) : context;
        this.mode = mode >= 0 ? mode : values.getInt(1, MODE_DROPDOWN);
        background = values.getDrawable(2);
        prompt = values.getText(3);
        dropDownWidth = values.getLayoutDimension(4, ViewGroup.LayoutParams.WRAP_CONTENT);
        gravity = values.getInt(5, gravity);
        x = values.getDimensionPixelOffset(6, 0);
        y = values.getDimensionPixelOffset(7, 0);
        values.recycle();
        setClickable(true);
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        super.onMeasure(widthSpec, heightSpec);
        if (mode != MODE_DROPDOWN || MeasureSpec.getMode(widthSpec) != MeasureSpec.AT_MOST || adapter == null) {
            return;
        }
        // It is as wide as its widest thing, so that it does not change when the user chooses.
        int widest = 0;
        View view = null;
        for (int i = 0; i < Math.min(adapter.getCount(), 15); i++) {
            view = adapter.getView(i, adapter.getViewTypeCount() == 1 ? view : null, this);
            view.measure(0, 0);
            widest = Math.max(widest, view.getMeasuredWidth());
        }
        int wanted = Math.max(getMeasuredWidth(), widest + getPaddingLeft() + getPaddingRight());
        setMeasuredDimension(Math.min(wanted, MeasureSpec.getSize(widthSpec)), getMeasuredHeight());
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        refresh();
        if (shown == null) {
            return;
        }
        int innerWidth = right - left - getPaddingLeft() - getPaddingRight();
        int innerHeight = bottom - top - getPaddingTop() - getPaddingBottom();
        LayoutParams params = shown.getLayoutParams();
        shown.measure(getChildMeasureSpec(MeasureSpec.makeMeasureSpec(innerWidth, MeasureSpec.EXACTLY), 0,
                params.width), getChildMeasureSpec(MeasureSpec.makeMeasureSpec(innerHeight, MeasureSpec.EXACTLY), 0,
                params.height));
        int side = Gravity.getAbsoluteGravity(gravity, getLayoutDirection()) & Gravity.HORIZONTAL_GRAVITY_MASK;
        int rest = innerWidth - shown.getMeasuredWidth();
        int childX = getPaddingLeft() + (side == Gravity.RIGHT ? rest : side == Gravity.CENTER_HORIZONTAL ? rest / 2
                : 0);
        int childY = getPaddingTop() + (innerHeight - shown.getMeasuredHeight()) / 2;
        shown.layout(childX, childY, childX + shown.getMeasuredWidth(), childY + shown.getMeasuredHeight());
    }

    @Override
    public int getBaseline() {
        int base = shown == null ? -1 : shown.getBaseline();
        return base < 0 ? -1 : shown.getTop() + base;
    }

    /** The view inside never gets the clicks, they belong to the spinner. */
    @Override
    public boolean onInterceptTouchEvent(android.view.MotionEvent event) {
        return true;
    }

    @Override
    public boolean performClick() {
        super.performClick();
        if (adapter == null) {
            return true;
        }
        if (mode == MODE_DIALOG) {
            AlertDialog.Builder builder = new AlertDialog.Builder(popupContext);
            if (prompt != null) {
                builder.setTitle(prompt);
            }
            dialog = builder.setSingleChoiceItems(new DropDown(adapter), selected, this).show();
            return true;
        }
        if (popup != null && popup.isShowing()) {
            popup.dismiss();
            return true;
        }
        popup = new ListPopupWindow(popupContext);
        popup.setAdapter(new DropDown(adapter));
        popup.setAnchorView(this);
        popup.setModal(true);
        popup.setWidth(dropDownWidth);
        popup.setHorizontalOffset(x);
        popup.setVerticalOffset(y);
        if (background != null) {
            popup.setBackgroundDrawable(background);
        }
        popup.setOnItemClickListener((parent, view, position, id) -> {
            setSelection(position);
            if (getOnItemClickListener() != null) {
                performItemClick(view, position, id);
            }
            popup.dismiss();
        });
        popup.show();
        popup.getListView().setChoiceMode(AbsListView.CHOICE_MODE_SINGLE);
        popup.getListView().setItemChecked(selected, true);
        popup.setSelection(Math.max(0, selected));
        return true;
    }

    @Override
    public void onClick(DialogInterface dialog, int position) {
        setSelection(position);
        dialog.dismiss();
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        if (popup != null && popup.isShowing()) {
            popup.dismiss();
        }
        if (dialog != null && dialog.isShowing()) {
            dialog.dismiss();
        }
    }

    @Override
    public void setEnabled(boolean isEnabled) {
        super.setEnabled(isEnabled);
        if (shown != null) {
            shown.setEnabled(isEnabled);
        }
    }

    public Context getPopupContext() {
        return popupContext;
    }

    public void setPopupBackgroundDrawable(Drawable drawable) {
        background = drawable;
    }

    public void setPopupBackgroundResource(int id) {
        setPopupBackgroundDrawable(popupContext.getDrawable(id));
    }

    public Drawable getPopupBackground() {
        return background;
    }

    public void setDropDownWidth(int width) {
        dropDownWidth = width;
    }

    public int getDropDownWidth() {
        return dropDownWidth;
    }

    public void setDropDownHorizontalOffset(int offset) {
        x = offset;
    }

    public int getDropDownHorizontalOffset() {
        return x;
    }

    public void setDropDownVerticalOffset(int offset) {
        y = offset;
    }

    public int getDropDownVerticalOffset() {
        return y;
    }

    public void setGravity(int gravity) {
        this.gravity = gravity;
        requestLayout();
    }

    public int getGravity() {
        return gravity;
    }

    public void setPrompt(CharSequence prompt) {
        this.prompt = prompt;
    }

    public void setPromptId(int id) {
        setPrompt(getContext().getText(id));
    }

    public CharSequence getPrompt() {
        return prompt;
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return Spinner.class.getName();
    }
}
