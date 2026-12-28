package android.widget;

import android.content.Context;
import android.view.Gravity;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.MenuItem;
import android.view.View;
import uno.MenuList;
import uno.MenuPopup;

public class PopupMenu {
    public interface OnMenuItemClickListener {
        boolean onMenuItemClick(MenuItem item);
    }

    public interface OnDismissListener {
        void onDismiss(PopupMenu menu);
    }

    private final Context context;
    private final MenuList menu;
    private final MenuPopup popup;
    private int gravity;
    private OnMenuItemClickListener onClick;
    private OnDismissListener onDismiss;

    public PopupMenu(Context context, View anchor) {
        this(context, anchor, Gravity.NO_GRAVITY);
    }

    public PopupMenu(Context context, View anchor, int gravity) {
        this(context, anchor, gravity, android.R.attr.popupMenuStyle, 0);
    }

    public PopupMenu(Context context, View anchor, int gravity, int fromTheme, int style) {
        this.context = context;
        menu = new MenuList(context);
        menu.setListener(item -> onClick != null && onClick.onMenuItemClick(item));
        popup = new MenuPopup(context, menu, anchor);
        popup.setOnClose(() -> {
            if (onDismiss != null) {
                onDismiss.onDismiss(this);
            }
        });
        setGravity(gravity);
    }

    public void setGravity(int gravity) {
        this.gravity = gravity;
        popup.setGravity(gravity == Gravity.NO_GRAVITY ? Gravity.START : gravity);
    }

    public int getGravity() {
        return gravity;
    }

    public View.OnTouchListener getDragToOpenListener() {
        return (view, event) -> false;
    }

    public Menu getMenu() {
        return menu;
    }

    public MenuInflater getMenuInflater() {
        return new MenuInflater(context);
    }

    public void inflate(int id) {
        getMenuInflater().inflate(id, menu);
    }

    public void show() {
        popup.showBelow();
    }

    public void dismiss() {
        popup.close();
    }

    public void setOnMenuItemClickListener(OnMenuItemClickListener listener) {
        onClick = listener;
    }

    public void setOnDismissListener(OnDismissListener listener) {
        onDismiss = listener;
    }

    public void setForceShowIcon(boolean isOn) {
    }
}
