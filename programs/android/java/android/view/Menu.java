package android.view;

import android.content.ComponentName;
import android.content.Intent;

public interface Menu {
    public static final int CATEGORY_ALTERNATIVE = 262144;
    public static final int CATEGORY_CONTAINER = 65536;
    public static final int CATEGORY_SECONDARY = 196608;
    public static final int CATEGORY_SYSTEM = 131072;
    public static final int FIRST = 1;
    public static final int FLAG_ALWAYS_PERFORM_CLOSE = 2;
    public static final int FLAG_APPEND_TO_GROUP = 1;
    public static final int FLAG_PERFORM_NO_CLOSE = 1;
    public static final int NONE = 0;
    public static final int SUPPORTED_MODIFIERS_MASK = 69647;

    MenuItem add(CharSequence title);

    MenuItem add(int titleId);

    MenuItem add(int group, int id, int order, CharSequence title);

    MenuItem add(int group, int id, int order, int titleId);

    SubMenu addSubMenu(CharSequence title);

    SubMenu addSubMenu(int titleId);

    SubMenu addSubMenu(int group, int id, int order, CharSequence title);

    SubMenu addSubMenu(int group, int id, int order, int titleId);

    int addIntentOptions(int group, int id, int order, ComponentName caller, Intent[] specifics, Intent intent,
            int flags, MenuItem[] result);

    void removeItem(int id);

    void removeGroup(int group);

    void clear();

    void setGroupCheckable(int group, boolean isCheckable, boolean isExclusive);

    void setGroupVisible(int group, boolean isVisible);

    void setGroupEnabled(int group, boolean isEnabled);

    boolean hasVisibleItems();

    MenuItem findItem(int id);

    int size();

    MenuItem getItem(int index);

    void close();

    boolean performShortcut(int code, KeyEvent event, int flags);

    boolean isShortcutKey(int code, KeyEvent event);

    boolean performIdentifierAction(int id, int flags);

    void setQwertyMode(boolean isOn);

    default void setGroupDividerEnabled(boolean isOn) {
    }
}
