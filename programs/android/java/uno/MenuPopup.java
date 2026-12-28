package uno;

import android.content.Context;
import android.view.Gravity;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.PopupWindow;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.List;

/** Shows a menu over the other views. */
public final class MenuPopup {
    private final Context context;
    private final MenuList menu;
    private final View anchor;
    private final PopupWindow popup;
    private Runnable onClose;
    private MenuList shown;
    private boolean isAt;
    private int x;
    private int y;
    private int gravity = Gravity.START;

    public MenuPopup(Context context, MenuList menu, View anchor) {
        this.context = context;
        this.menu = menu;
        this.anchor = anchor;
        popup = new PopupWindow(context, null, android.R.attr.popupMenuStyle);
        popup.setFocusable(true);
        popup.setOutsideTouchable(true);
        popup.setOnDismissListener(() -> {
            if (onClose != null && shown == null) {
                onClose.run();
            }
        });
    }

    public void setOnClose(Runnable onClose) {
        this.onClose = onClose;
    }

    public void setGravity(int gravity) {
        this.gravity = gravity;
    }

    public boolean isShowing() {
        return popup.isShowing();
    }

    public void close() {
        shown = null;
        popup.dismiss();
    }

    /** Shows it at a place in the view it belongs to. */
    public void showAt(int x, int y) {
        isAt = true;
        this.x = x;
        this.y = y;
        show(menu);
    }

    /** Shows it below the view it belongs to. */
    public void showBelow() {
        show(menu);
    }

    private void show(MenuList what) {
        shown = what;
        popup.dismiss();
        View content = make(what);
        content.measure(View.MeasureSpec.makeMeasureSpec(Stage.get().width(), View.MeasureSpec.AT_MOST), 0);
        int width = Math.min(Math.max(content.getMeasuredWidth(), 160), Stage.get().width() - 16);
        popup.setContentView(content);
        popup.setWidth(width);
        popup.setHeight(ViewGroup.LayoutParams.WRAP_CONTENT);
        int[] place = new int[2];
        anchor.getLocationOnScreen(place);
        if (isAt) {
            int left = Math.max(8, Math.min(place[0] + x, Stage.get().width() - width - 8));
            int top = Math.max(8, Math.min(place[1] + y, Stage.get().height() - content.getMeasuredHeight() - 24));
            popup.showAtLocation(anchor, Gravity.TOP | Gravity.LEFT, left, top);
        } else {
            popup.showAsDropDown(anchor, 0, 0, gravity);
        }
        shown = null;
    }

    private View make(MenuList what) {
        LinearLayout list = new LinearLayout(context);
        list.setOrientation(LinearLayout.VERTICAL);
        LayoutInflater inflater = LayoutInflater.from(context);
        if (what.title() != null && what.title().length() > 0) {
            TextView head = new TextView(context);
            head.setTextAppearance(android.R.style.TextAppearance_DeviceDefault_Small);
            head.setText(what.title());
            head.setPadding(16, 8, 16, 8);
            list.addView(head);
        }
        List<MenuLine> lines = what.visible();
        lines.removeIf(MenuLine::isButton);
        boolean hasIcons = false;
        for (MenuLine line : lines) {
            hasIcons |= line.getIcon() != null && line.isCheckable();
        }
        for (MenuLine line : lines) {
            View row = inflater.inflate(uno.R.layout.look_menu_item, list, false);
            ImageView icon = row.findViewById(android.R.id.icon);
            icon.setImageDrawable(line.getIcon());
            icon.setVisibility(hasIcons ? View.VISIBLE : View.GONE);
            ((TextView) row.findViewById(android.R.id.title)).setText(line.getTitle());
            ImageView check = row.findViewById(android.R.id.checkbox);
            check.setVisibility(line.isCheckable() ? View.VISIBLE : View.GONE);
            check.setImageResource(line.isExclusive() ? line.isChecked() ? uno.R.drawable.look_radio_on
                    : uno.R.drawable.look_radio_off : line.isChecked() ? uno.R.drawable.look_check_on
                    : uno.R.drawable.look_check_off);
            row.setEnabled(line.isEnabled());
            row.findViewById(android.R.id.title).setEnabled(line.isEnabled());
            row.setFocusable(true);
            row.setOnClickListener(view -> choose(line));
            list.addView(row);
        }
        ScrollView scroll = new ScrollView(context);
        scroll.addView(list);
        return scroll;
    }

    private void choose(MenuLine line) {
        if (line.hasSubMenu()) {
            show((MenuList) line.getSubMenu());
            return;
        }
        popup.dismiss();
        line.choose();
    }
}
