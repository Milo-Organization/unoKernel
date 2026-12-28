package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.Rect;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;

/** A list that floats next to a view. */
public class ListPopupWindow {
    public static final int INPUT_METHOD_FROM_FOCUSABLE = 0;
    public static final int INPUT_METHOD_NEEDED = 1;
    public static final int INPUT_METHOD_NOT_NEEDED = 2;
    public static final int MATCH_PARENT = -1;
    public static final int POSITION_PROMPT_ABOVE = 0;
    public static final int POSITION_PROMPT_BELOW = 1;
    public static final int WRAP_CONTENT = -2;
    private final Context context;
    private final PopupWindow popup;
    private ListAdapter adapter;
    private ListView list;
    private View anchor;
    private int width = WRAP_CONTENT;
    private int height = WRAP_CONTENT;
    private int x;
    private int y;
    private int gravity = Gravity.NO_GRAVITY;
    private boolean isModal;
    private Drawable selector;
    private View prompt;
    private int promptPlace = POSITION_PROMPT_ABOVE;
    private AdapterView.OnItemClickListener onClick;
    private AdapterView.OnItemSelectedListener onSelect;

    public ListPopupWindow(Context context) {
        this(context, null);
    }

    public ListPopupWindow(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.listPopupWindowStyle);
    }

    public ListPopupWindow(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public ListPopupWindow(Context context, AttributeSet attributes, int fromTheme, int style) {
        this.context = context;
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
            android.R.attr.dropDownHorizontalOffset, android.R.attr.dropDownVerticalOffset}, fromTheme, style);
        x = values.getDimensionPixelOffset(0, 0);
        y = values.getDimensionPixelOffset(1, 0);
        values.recycle();
        popup = new PopupWindow(context, attributes, fromTheme, style);
        popup.setOutsideTouchable(true);
    }

    public void setAdapter(ListAdapter adapter) {
        this.adapter = adapter;
        if (list != null) {
            list.setAdapter(adapter);
        }
    }

    public void show() {
        if (adapter == null) {
            throw new IllegalStateException("ListPopupWindow has no adapter");
        }
        int most = uno.Stage.get().width() - 16;
        list = new ListView(context, null, android.R.attr.dropDownListViewStyle);
        list.setAdapter(adapter);
        list.setOnItemClickListener(onClick);
        list.setOnItemSelectedListener(onSelect);
        list.setFocusable(isModal);
        list.setFocusableInTouchMode(isModal);
        if (selector != null) {
            list.setSelector(selector);
        }
        int wide = width == MATCH_PARENT ? most : width == WRAP_CONTENT ? anchor.getWidth() : width;
        if (width == WRAP_CONTENT && adapter.getCount() > 0) {
            wide = Math.max(wide, Math.min(most, list.measureWidest(most)));
        }
        View content = list;
        if (prompt != null) {
            LinearLayout both = new LinearLayout(context);
            both.setOrientation(LinearLayout.VERTICAL);
            both.addView(list, new LinearLayout.LayoutParams(MATCH_PARENT, 0, 1));
            both.addView(prompt, promptPlace == POSITION_PROMPT_ABOVE ? 0 : 1);
            content = both;
        }
        boolean wasShowing = popup.isShowing();
        if (wasShowing) {
            PopupWindow.OnDismissListener kept = onDismiss;
            popup.setOnDismissListener(null);
            popup.dismiss();
            popup.setOnDismissListener(kept);
        }
        popup.setContentView(content);
        popup.setWidth(wide);
        popup.setHeight(height == MATCH_PARENT ? WRAP_CONTENT : height);
        popup.setFocusable(isModal);
        popup.showAsDropDown(anchor, x, y, gravity == Gravity.NO_GRAVITY ? Gravity.START : gravity);
    }

    public void postShow() {
        anchor.post(this::show);
    }

    public void dismiss() {
        popup.dismiss();
        popup.setContentView(null);
        list = null;
    }

    private PopupWindow.OnDismissListener onDismiss;

    public void setOnDismissListener(PopupWindow.OnDismissListener listener) {
        onDismiss = listener;
        popup.setOnDismissListener(listener);
    }

    public boolean isShowing() {
        return popup.isShowing();
    }

    public ListView getListView() {
        return list;
    }

    public void setAnchorView(View view) {
        anchor = view;
    }

    public View getAnchorView() {
        return anchor;
    }

    public void setModal(boolean isOn) {
        isModal = isOn;
    }

    public boolean isModal() {
        return isModal;
    }

    public void setOnItemClickListener(AdapterView.OnItemClickListener listener) {
        onClick = listener;
        if (list != null) {
            list.setOnItemClickListener(listener);
        }
    }

    public void setOnItemSelectedListener(AdapterView.OnItemSelectedListener listener) {
        onSelect = listener;
    }

    public void setPromptView(View view) {
        prompt = view;
    }

    public void setPromptPosition(int place) {
        promptPlace = place;
    }

    public int getPromptPosition() {
        return promptPlace;
    }

    public void setListSelector(Drawable drawable) {
        selector = drawable;
    }

    public void setSelection(int position) {
        if (list != null) {
            list.setSelection(position);
        }
    }

    public void clearListSelection() {
        if (list != null) {
            list.selected = AdapterView.INVALID_POSITION;
            list.invalidateViews();
        }
    }

    public boolean performItemClick(int position) {
        if (!isShowing()) {
            return false;
        }
        if (onClick != null) {
            onClick.onItemClick(list, list.getChildAt(position - list.getFirstVisiblePosition()), position, adapter
                    .getItemId(position));
        }
        return true;
    }

    public Object getSelectedItem() {
        return list == null ? null : list.getSelectedItem();
    }

    public int getSelectedItemPosition() {
        return list == null ? AdapterView.INVALID_POSITION : list.getSelectedItemPosition();
    }

    public long getSelectedItemId() {
        return list == null ? AdapterView.INVALID_ROW_ID : list.getSelectedItemId();
    }

    public View getSelectedView() {
        return list == null ? null : list.getSelectedView();
    }

    public boolean onKeyDown(int code, KeyEvent event) {
        boolean isMove = code == KeyEvent.KEYCODE_DPAD_DOWN || code == KeyEvent.KEYCODE_DPAD_UP;
        boolean isEnter = code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER;
        if (!isShowing() || !isMove && !(isEnter && list.getSelectedItemPosition() >= 0)) {
            return false;
        }
        return list.onKeyDown(code, event);
    }

    public boolean onKeyUp(int code, KeyEvent event) {
        return false;
    }

    public boolean onKeyPreIme(int code, KeyEvent event) {
        if (code == KeyEvent.KEYCODE_BACK && isShowing()) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                dismiss();
            }
            return true;
        }
        return false;
    }

    public View.OnTouchListener createDragToOpenListener(View view) {
        return (touched, event) -> false;
    }

    public Drawable getBackground() {
        return popup.getBackground();
    }

    public void setBackgroundDrawable(Drawable drawable) {
        popup.setBackgroundDrawable(drawable);
    }

    public int getWidth() {
        return width;
    }

    public void setWidth(int width) {
        this.width = width;
    }

    public void setContentWidth(int content) {
        Rect padding = new Rect();
        if (popup.getBackground() != null) {
            popup.getBackground().getPadding(padding);
        }
        width = content + padding.left + padding.right;
    }

    public int getHeight() {
        return height;
    }

    public void setHeight(int height) {
        this.height = height;
    }

    public int getHorizontalOffset() {
        return x;
    }

    public void setHorizontalOffset(int offset) {
        x = offset;
    }

    public int getVerticalOffset() {
        return y;
    }

    public void setVerticalOffset(int offset) {
        y = offset;
    }

    public void setDropDownGravity(int gravity) {
        this.gravity = gravity;
    }

    public int getAnimationStyle() {
        return popup.getAnimationStyle();
    }

    public void setAnimationStyle(int style) {
        popup.setAnimationStyle(style);
    }

    public int getInputMethodMode() {
        return popup.getInputMethodMode();
    }

    public void setInputMethodMode(int mode) {
        popup.setInputMethodMode(mode);
    }

    public boolean isInputMethodNotNeeded() {
        return popup.getInputMethodMode() == INPUT_METHOD_NOT_NEEDED;
    }

    public int getSoftInputMode() {
        return popup.getSoftInputMode();
    }

    public void setSoftInputMode(int mode) {
        popup.setSoftInputMode(mode);
    }

    public void setWindowLayoutType(int type) {
        popup.setWindowLayoutType(type);
    }

    public void setEpicenterBounds(Rect bounds) {
    }

    public Rect getEpicenterBounds() {
        return null;
    }
}
