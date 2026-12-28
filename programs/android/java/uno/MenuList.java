package uno;

import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.drawable.Drawable;
import android.view.ContextMenu;
import android.view.KeyEvent;
import android.view.Menu;
import android.view.MenuItem;
import android.view.SubMenu;
import android.view.View;
import java.util.ArrayList;
import java.util.List;

/** The lines of a menu, no matter where they are shown. */
public final class MenuList implements ContextMenu, SubMenu {
    private final Context context;
    private final List<MenuLine> lines = new ArrayList<>();
    private MenuItem.OnMenuItemClickListener listener;
    private MenuList above;
    private MenuLine line;
    private CharSequence title;
    private Runnable watcher;
    private boolean hasDividers;

    public MenuList(Context context) {
        this.context = context;
    }

    /** Who hears about every line that is chosen and that has no listener. */
    public void setListener(MenuItem.OnMenuItemClickListener listener) {
        this.listener = listener;
    }

    /** What to do when the menu becomes another one. */
    public void setWatcher(Runnable watcher) {
        this.watcher = watcher;
    }

    void changed() {
        if (watcher != null) {
            watcher.run();
        }
        if (above != null) {
            above.changed();
        }
    }

    boolean tell(MenuItem item) {
        return above != null ? above.tell(item) : listener != null && listener.onMenuItemClick(item);
    }

    void uncheck(int group) {
        for (MenuLine each : lines) {
            if (each.getGroupId() == group && each.isExclusive()) {
                each.clearCheck();
            }
        }
    }

    public CharSequence title() {
        return title;
    }

    public boolean hasDividers() {
        return hasDividers;
    }

    public List<MenuLine> visible() {
        List<MenuLine> result = new ArrayList<>();
        for (MenuLine each : lines) {
            if (each.isVisible()) {
                result.add(each);
            }
        }
        return result;
    }

    public void setInfo(ContextMenuInfo info) {
        for (MenuLine each : lines) {
            if (each.getMenuInfo() == null) {
                each.setInfo(info);
            }
        }
    }

    // ---- Lines ----

    @Override
    public MenuItem add(int group, int id, int order, CharSequence title) {
        MenuLine made = new MenuLine(context, this, group, id, order, title);
        int place = lines.size();
        while (place > 0 && lines.get(place - 1).getOrder() > order) {
            place--;
        }
        lines.add(place, made);
        changed();
        return made;
    }

    @Override
    public MenuItem add(int group, int id, int order, int titleId) {
        return add(group, id, order, context.getText(titleId));
    }

    @Override
    public MenuItem add(CharSequence title) {
        return add(NONE, NONE, NONE, title);
    }

    @Override
    public MenuItem add(int titleId) {
        return add(NONE, NONE, NONE, titleId);
    }

    @Override
    public SubMenu addSubMenu(int group, int id, int order, CharSequence title) {
        MenuLine made = (MenuLine) add(group, id, order, title);
        MenuList inner = new MenuList(context);
        inner.above = this;
        inner.line = made;
        inner.title = title;
        made.setInner(inner);
        return inner;
    }

    @Override
    public SubMenu addSubMenu(int group, int id, int order, int titleId) {
        return addSubMenu(group, id, order, context.getText(titleId));
    }

    @Override
    public SubMenu addSubMenu(CharSequence title) {
        return addSubMenu(NONE, NONE, NONE, title);
    }

    @Override
    public SubMenu addSubMenu(int titleId) {
        return addSubMenu(NONE, NONE, NONE, titleId);
    }

    @Override
    public int addIntentOptions(int group, int id, int order, ComponentName caller, Intent[] specifics,
            Intent intent, int flags, MenuItem[] result) {
        return 0;
    }

    @Override
    public void removeItem(int id) {
        for (MenuLine each : lines) {
            if (each.getItemId() == id) {
                lines.remove(each);
                changed();
                return;
            }
        }
    }

    @Override
    public void removeGroup(int group) {
        lines.removeIf(each -> each.getGroupId() == group);
        changed();
    }

    @Override
    public void clear() {
        lines.clear();
        changed();
    }

    @Override
    public void setGroupCheckable(int group, boolean isCheckable, boolean isExclusive) {
        for (MenuLine each : lines) {
            if (each.getGroupId() == group) {
                each.setExclusive(isExclusive);
                each.setCheckable(isCheckable);
            }
        }
    }

    @Override
    public void setGroupVisible(int group, boolean isVisible) {
        for (MenuLine each : lines) {
            if (each.getGroupId() == group) {
                each.setVisible(isVisible);
            }
        }
    }

    @Override
    public void setGroupEnabled(int group, boolean isEnabled) {
        for (MenuLine each : lines) {
            if (each.getGroupId() == group) {
                each.setEnabled(isEnabled);
            }
        }
    }

    @Override
    public void setGroupDividerEnabled(boolean isOn) {
        hasDividers = isOn;
    }

    @Override
    public boolean hasVisibleItems() {
        return !visible().isEmpty();
    }

    @Override
    public MenuItem findItem(int id) {
        for (MenuLine each : lines) {
            MenuItem found = each.getItemId() == id ? each : each.hasSubMenu() ? each.getSubMenu().findItem(id)
                    : null;
            if (found != null) {
                return found;
            }
        }
        return null;
    }

    @Override
    public int size() {
        return lines.size();
    }

    @Override
    public MenuItem getItem(int index) {
        return lines.get(index);
    }

    @Override
    public void close() {
    }

    // ---- Keys ----

    private MenuLine shortcut(int code, KeyEvent event) {
        int held = KeyEvent.META_SHIFT_ON | KeyEvent.META_CTRL_ON | KeyEvent.META_ALT_ON;
        char letter = Character.toLowerCase((char) event.getUnicodeChar(0));
        for (MenuLine each : lines) {
            if (each.hasSubMenu()) {
                MenuLine found = ((MenuList) each.getSubMenu()).shortcut(code, event);
                if (found != null) {
                    return found;
                }
            }
            if (letter != 0 && each.isEnabled() && each.getAlphabeticShortcut() == letter && (event.getMetaState()
                    & held) == (each.getAlphabeticModifiers() & held)) {
                return each;
            }
        }
        return null;
    }

    @Override
    public boolean performShortcut(int code, KeyEvent event, int flags) {
        MenuLine found = shortcut(code, event);
        return found != null && found.choose();
    }

    @Override
    public boolean isShortcutKey(int code, KeyEvent event) {
        return shortcut(code, event) != null;
    }

    @Override
    public boolean performIdentifierAction(int id, int flags) {
        MenuItem found = findItem(id);
        return found != null && ((MenuLine) found).choose();
    }

    @Override
    public void setQwertyMode(boolean isOn) {
    }

    // ---- The head of a menu ----

    @Override
    public MenuList setHeaderTitle(CharSequence title) {
        this.title = title;
        return this;
    }

    @Override
    public MenuList setHeaderTitle(int id) {
        return setHeaderTitle(context.getText(id));
    }

    @Override
    public MenuList setHeaderIcon(int id) {
        return this;
    }

    @Override
    public MenuList setHeaderIcon(Drawable icon) {
        return this;
    }

    @Override
    public MenuList setHeaderView(View view) {
        return this;
    }

    @Override
    public void clearHeader() {
        title = null;
    }

    @Override
    public SubMenu setIcon(int id) {
        line.setIcon(id);
        return this;
    }

    @Override
    public SubMenu setIcon(Drawable icon) {
        line.setIcon(icon);
        return this;
    }

    @Override
    public MenuItem getItem() {
        return line;
    }
}
