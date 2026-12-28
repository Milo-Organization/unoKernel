package android.widget;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.database.DataSetObserver;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.text.Editable;
import android.text.Selection;
import android.text.TextWatcher;
import android.util.AttributeSet;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;

/** A text field that suggests texts while the user types. */
public class AutoCompleteTextView extends EditText implements Filter.FilterListener {
    public interface Validator {
        boolean isValid(CharSequence text);

        CharSequence fixText(CharSequence text);
    }

    public interface OnDismissListener {
        void onDismiss();
    }

    private final ListPopupWindow popup;
    private ListAdapter adapter;
    private Filter filter;
    private DataSetObserver watcher;
    private int threshold = 2;
    private int anchorId;
    private boolean isFilling;
    private CharSequence hint;
    private Validator validator;
    private AdapterView.OnItemClickListener onClick;
    private AdapterView.OnItemSelectedListener onSelect;

    public AutoCompleteTextView(Context context) {
        this(context, null);
    }

    public AutoCompleteTextView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.autoCompleteTextViewStyle);
    }

    public AutoCompleteTextView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public AutoCompleteTextView(Context context, AttributeSet attributes, int fromTheme, int style) {
        this(context, attributes, fromTheme, style, null);
    }

    public AutoCompleteTextView(Context context, AttributeSet attributes, int fromTheme, int style,
            Resources.Theme popupTheme) {
        super(context, attributes, fromTheme, style);
        popup = new ListPopupWindow(context);
        popup.setOnItemClickListener((parent, view, position, id) -> complete(view, position, id));
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
            android.R.attr.completionThreshold, android.R.attr.completionHint, android.R.attr.dropDownWidth,
            android.R.attr.dropDownHeight, android.R.attr.dropDownAnchor}, fromTheme, style);
        threshold = values.getInt(0, 2);
        hint = values.getText(1);
        popup.setWidth(values.getLayoutDimension(2, ViewGroup.LayoutParams.WRAP_CONTENT));
        popup.setHeight(values.getLayoutDimension(3, ViewGroup.LayoutParams.WRAP_CONTENT));
        anchorId = values.getResourceId(4, 0);
        values.recycle();
        addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int next) {
            }

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {
            }

            @Override
            public void afterTextChanged(Editable text) {
                refreshAutoCompleteResults();
            }
        });
    }

    public <T extends ListAdapter & Filterable> void setAdapter(T next) {
        if (watcher == null) {
            watcher = new DataSetObserver() {
                @Override
                public void onChanged() {
                    if (isPopupShowing()) {
                        showDropDown();
                    }
                }
            };
        } else if (adapter != null) {
            adapter.unregisterDataSetObserver(watcher);
        }
        adapter = next;
        filter = next == null ? null : next.getFilter();
        if (next != null) {
            next.registerDataSetObserver(watcher);
        }
        popup.setAdapter(next);
    }

    public ListAdapter getAdapter() {
        return adapter;
    }

    protected Filter getFilter() {
        return filter;
    }

    public final void refreshAutoCompleteResults() {
        if (isFilling || filter == null || !isFocused()) {
            return;
        }
        if (enoughToFilter()) {
            performFiltering(getText(), 0);
        } else {
            dismissDropDown();
        }
    }

    public boolean enoughToFilter() {
        return getText().length() >= threshold;
    }

    protected void performFiltering(CharSequence text, int code) {
        filter.filter(text, this);
    }

    @Override
    public void onFilterComplete(int count) {
        if (count > 0 && enoughToFilter() && isFocused() && hasWindowFocus() && !isFilling) {
            showDropDown();
        } else {
            dismissDropDown();
        }
    }

    private void complete(View view, int position, long id) {
        Object chosen = adapter.getItem(position);
        isFilling = true;
        replaceText(convertSelectionToString(chosen));
        isFilling = false;
        if (onClick != null) {
            onClick.onItemClick(popup.getListView(), view, position, id);
        }
        dismissDropDown();
    }

    protected CharSequence convertSelectionToString(Object chosen) {
        return filter.convertResultToString(chosen);
    }

    protected void replaceText(CharSequence text) {
        setText(text);
        Selection.setSelection(getText(), getText().length());
    }

    public void setText(CharSequence text, boolean filters) {
        isFilling = !filters;
        setText(text);
        isFilling = false;
    }

    public void performCompletion() {
        int position = popup.getSelectedItemPosition();
        if (isPopupShowing() && position >= 0) {
            complete(popup.getSelectedView(), position, adapter.getItemId(position));
        }
    }

    public boolean isPerformingCompletion() {
        return isFilling;
    }

    public void showDropDown() {
        if (adapter == null || !isAttachedToWindow()) {
            return;
        }
        View anchor = anchorId == 0 ? this : getRootView().findViewById(anchorId);
        popup.setAnchorView(anchor == null ? this : anchor);
        popup.show();
    }

    public void dismissDropDown() {
        if (popup.isShowing()) {
            popup.dismiss();
        }
    }

    public boolean isPopupShowing() {
        return popup.isShowing();
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (isPopupShowing()) {
            boolean isEnter = code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER;
            if (isEnter && popup.getSelectedItemPosition() >= 0) {
                performCompletion();
                return true;
            }
            if (popup.onKeyDown(code, event)) {
                return true;
            }
        } else if (code == KeyEvent.KEYCODE_DPAD_DOWN && filter != null && getText().length() == length() && event
                .hasNoModifiers() && enoughToFilter()) {
            refreshAutoCompleteResults();
            return true;
        }
        return super.onKeyDown(code, event);
    }

    @Override
    public boolean onKeyPreIme(int code, KeyEvent event) {
        return popup.onKeyPreIme(code, event) || super.onKeyPreIme(code, event);
    }

    @Override
    protected void onFocusChanged(boolean hasFocus, int direction, Rect from) {
        super.onFocusChanged(hasFocus, direction, from);
        if (!hasFocus) {
            performValidation();
            // A click on a suggestion comes right after this.
            postDelayed(() -> {
                if (!isFocused()) {
                    dismissDropDown();
                }
            }, 200);
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        dismissDropDown();
        super.onDetachedFromWindow();
    }

    public void setValidator(Validator validator) {
        this.validator = validator;
    }

    public Validator getValidator() {
        return validator;
    }

    public void performValidation() {
        if (validator != null && getText().length() > 0 && !validator.isValid(getText())) {
            setText(validator.fixText(getText()));
        }
    }

    public void setThreshold(int letters) {
        threshold = Math.max(1, letters);
    }

    public int getThreshold() {
        return threshold;
    }

    public void setCompletionHint(CharSequence hint) {
        this.hint = hint;
    }

    public CharSequence getCompletionHint() {
        return hint;
    }

    public void setOnItemClickListener(AdapterView.OnItemClickListener listener) {
        onClick = listener;
    }

    public AdapterView.OnItemClickListener getOnItemClickListener() {
        return onClick;
    }

    public void setOnItemSelectedListener(AdapterView.OnItemSelectedListener listener) {
        onSelect = listener;
        popup.setOnItemSelectedListener(listener);
    }

    public AdapterView.OnItemSelectedListener getOnItemSelectedListener() {
        return onSelect;
    }

    public void setOnDismissListener(OnDismissListener listener) {
        popup.setOnDismissListener(listener == null ? null : listener::onDismiss);
    }

    public void setListSelection(int position) {
        popup.setSelection(position);
    }

    public int getListSelection() {
        return popup.getSelectedItemPosition();
    }

    public void clearListSelection() {
        popup.clearListSelection();
    }

    public void setDropDownWidth(int width) {
        popup.setWidth(width);
    }

    public int getDropDownWidth() {
        return popup.getWidth();
    }

    public void setDropDownHeight(int height) {
        popup.setHeight(height);
    }

    public int getDropDownHeight() {
        return popup.getHeight();
    }

    public void setDropDownAnchor(int id) {
        anchorId = id;
    }

    public int getDropDownAnchor() {
        return anchorId;
    }

    public void setDropDownBackgroundDrawable(Drawable drawable) {
        popup.setBackgroundDrawable(drawable);
    }

    public void setDropDownBackgroundResource(int id) {
        popup.setBackgroundDrawable(getContext().getDrawable(id));
    }

    public Drawable getDropDownBackground() {
        return popup.getBackground();
    }

    public void setDropDownVerticalOffset(int offset) {
        popup.setVerticalOffset(offset);
    }

    public int getDropDownVerticalOffset() {
        return popup.getVerticalOffset();
    }

    public void setDropDownHorizontalOffset(int offset) {
        popup.setHorizontalOffset(offset);
    }

    public int getDropDownHorizontalOffset() {
        return popup.getHorizontalOffset();
    }

    public void setInputMethodMode(int mode) {
        popup.setInputMethodMode(mode);
    }

    public int getInputMethodMode() {
        return popup.getInputMethodMode();
    }
}
