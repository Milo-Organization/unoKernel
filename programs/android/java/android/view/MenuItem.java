package android.view;

import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.PorterDuff;
import android.graphics.drawable.Drawable;

public interface MenuItem {
    public static final int SHOW_AS_ACTION_ALWAYS = 2;
    public static final int SHOW_AS_ACTION_COLLAPSE_ACTION_VIEW = 8;
    public static final int SHOW_AS_ACTION_IF_ROOM = 1;
    public static final int SHOW_AS_ACTION_NEVER = 0;
    public static final int SHOW_AS_ACTION_WITH_TEXT = 4;

    interface OnMenuItemClickListener {
        boolean onMenuItemClick(MenuItem item);
    }

    interface OnActionExpandListener {
        boolean onMenuItemActionExpand(MenuItem item);

        boolean onMenuItemActionCollapse(MenuItem item);
    }

    int getItemId();

    int getGroupId();

    int getOrder();

    MenuItem setTitle(CharSequence title);

    MenuItem setTitle(int id);

    CharSequence getTitle();

    MenuItem setTitleCondensed(CharSequence title);

    CharSequence getTitleCondensed();

    MenuItem setIcon(Drawable icon);

    MenuItem setIcon(int id);

    Drawable getIcon();

    default MenuItem setIconTintList(ColorStateList tint) {
        return this;
    }

    default ColorStateList getIconTintList() {
        return null;
    }

    default MenuItem setIconTintMode(PorterDuff.Mode mode) {
        return this;
    }

    default PorterDuff.Mode getIconTintMode() {
        return null;
    }

    MenuItem setIntent(Intent intent);

    Intent getIntent();

    MenuItem setShortcut(char number, char letter);

    default MenuItem setShortcut(char number, char letter, int numberHeld, int letterHeld) {
        return setShortcut(number, letter);
    }

    MenuItem setNumericShortcut(char number);

    default MenuItem setNumericShortcut(char number, int held) {
        return setNumericShortcut(number);
    }

    char getNumericShortcut();

    default int getNumericModifiers() {
        return KeyEvent.META_CTRL_ON;
    }

    MenuItem setAlphabeticShortcut(char letter);

    default MenuItem setAlphabeticShortcut(char letter, int held) {
        return setAlphabeticShortcut(letter);
    }

    char getAlphabeticShortcut();

    default int getAlphabeticModifiers() {
        return KeyEvent.META_CTRL_ON;
    }

    MenuItem setCheckable(boolean isCheckable);

    boolean isCheckable();

    MenuItem setChecked(boolean isChecked);

    boolean isChecked();

    MenuItem setVisible(boolean isVisible);

    boolean isVisible();

    MenuItem setEnabled(boolean isEnabled);

    boolean isEnabled();

    boolean hasSubMenu();

    SubMenu getSubMenu();

    MenuItem setOnMenuItemClickListener(OnMenuItemClickListener listener);

    ContextMenu.ContextMenuInfo getMenuInfo();

    void setShowAsAction(int how);

    MenuItem setShowAsActionFlags(int how);

    MenuItem setActionView(View view);

    MenuItem setActionView(int id);

    View getActionView();

    MenuItem setActionProvider(ActionProvider provider);

    ActionProvider getActionProvider();

    boolean expandActionView();

    boolean collapseActionView();

    boolean isActionViewExpanded();

    MenuItem setOnActionExpandListener(OnActionExpandListener listener);

    default MenuItem setContentDescription(CharSequence text) {
        return this;
    }

    default CharSequence getContentDescription() {
        return null;
    }

    default MenuItem setTooltipText(CharSequence text) {
        return this;
    }

    default CharSequence getTooltipText() {
        return null;
    }
}
