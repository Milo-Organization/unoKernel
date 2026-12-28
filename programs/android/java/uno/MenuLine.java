package uno;

import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.drawable.Drawable;
import android.view.ActionProvider;
import android.view.ContextMenu;
import android.view.KeyEvent;
import android.view.LayoutInflater;
import android.view.MenuItem;
import android.view.SubMenu;
import android.view.View;

/** One line of a menu. */
public final class MenuLine implements MenuItem {
    private final Context context;
    private final MenuList menu;
    private final int group;
    private final int id;
    private final int order;
    private MenuList inner;
    private CharSequence title;
    private CharSequence shortTitle;
    private Drawable icon;
    private ColorStateList tint;
    private Intent intent;
    private char number;
    private char letter;
    private int letterHeld = KeyEvent.META_CTRL_ON;
    private boolean isCheckable;
    private boolean isExclusive;
    private boolean isChecked;
    private boolean isVisible = true;
    private boolean isEnabled = true;
    private OnMenuItemClickListener listener;
    private OnActionExpandListener expandListener;
    private ContextMenu.ContextMenuInfo info;
    private int how;
    private boolean isButton;
    private View view;
    private ActionProvider provider;
    private boolean isExpanded;
    private CharSequence description;
    private CharSequence tooltip;

    MenuLine(Context context, MenuList menu, int group, int id, int order, CharSequence title) {
        this.context = context;
        this.menu = menu;
        this.group = group;
        this.id = id;
        this.order = order;
        this.title = title;
    }

    private MenuLine changed() {
        menu.changed();
        return this;
    }

    void setInner(MenuList inner) {
        this.inner = inner;
    }

    void setExclusive(boolean isExclusive) {
        this.isExclusive = isExclusive;
    }

    void setInfo(ContextMenu.ContextMenuInfo info) {
        this.info = info;
    }

    /** Whether only one line of its group can be checked. */
    public boolean isExclusive() {
        return isExclusive;
    }

    public int how() {
        return how;
    }

    /** Whether the line is a button of a bar already and not needed in the list. */
    public boolean isButton() {
        return isButton;
    }

    public void setButton(boolean isButton) {
        this.isButton = isButton;
    }

    /** Does what the line is there for. */
    public boolean choose() {
        if (!isEnabled) {
            return false;
        }
        if (listener != null && listener.onMenuItemClick(this) || menu.tell(this)) {
            return true;
        }
        if (intent != null) {
            context.startActivity(intent);
            return true;
        }
        return provider != null && provider.onPerformDefaultAction();
    }

    @Override
    public int getItemId() {
        return id;
    }

    @Override
    public int getGroupId() {
        return group;
    }

    @Override
    public int getOrder() {
        return order;
    }

    @Override
    public MenuItem setTitle(CharSequence title) {
        this.title = title;
        return changed();
    }

    @Override
    public MenuItem setTitle(int id) {
        return setTitle(context.getText(id));
    }

    @Override
    public CharSequence getTitle() {
        return title;
    }

    @Override
    public MenuItem setTitleCondensed(CharSequence title) {
        shortTitle = title;
        return changed();
    }

    @Override
    public CharSequence getTitleCondensed() {
        return shortTitle == null ? title : shortTitle;
    }

    @Override
    public MenuItem setIcon(Drawable icon) {
        this.icon = icon;
        return changed();
    }

    @Override
    public MenuItem setIcon(int id) {
        return setIcon(id == 0 ? null : context.getDrawable(id));
    }

    @Override
    public Drawable getIcon() {
        if (icon != null && tint != null) {
            icon = icon.mutate();
            icon.setTintList(tint);
        }
        return icon;
    }

    @Override
    public MenuItem setIconTintList(ColorStateList tint) {
        this.tint = tint;
        return changed();
    }

    @Override
    public ColorStateList getIconTintList() {
        return tint;
    }

    @Override
    public MenuItem setIntent(Intent intent) {
        this.intent = intent;
        return this;
    }

    @Override
    public Intent getIntent() {
        return intent;
    }

    @Override
    public MenuItem setShortcut(char number, char letter) {
        this.number = number;
        this.letter = Character.toLowerCase(letter);
        return this;
    }

    @Override
    public MenuItem setNumericShortcut(char number) {
        this.number = number;
        return this;
    }

    @Override
    public char getNumericShortcut() {
        return number;
    }

    @Override
    public MenuItem setAlphabeticShortcut(char letter) {
        this.letter = Character.toLowerCase(letter);
        return this;
    }

    @Override
    public MenuItem setAlphabeticShortcut(char letter, int held) {
        letterHeld = held;
        return setAlphabeticShortcut(letter);
    }

    @Override
    public char getAlphabeticShortcut() {
        return letter;
    }

    @Override
    public int getAlphabeticModifiers() {
        return letterHeld;
    }

    @Override
    public MenuItem setCheckable(boolean isCheckable) {
        this.isCheckable = isCheckable;
        return changed();
    }

    @Override
    public boolean isCheckable() {
        return isCheckable;
    }

    @Override
    public MenuItem setChecked(boolean isChecked) {
        if (isExclusive && isChecked) {
            menu.uncheck(group);
        }
        this.isChecked = isChecked;
        return changed();
    }

    void clearCheck() {
        isChecked = false;
    }

    @Override
    public boolean isChecked() {
        return isChecked;
    }

    @Override
    public MenuItem setVisible(boolean isVisible) {
        this.isVisible = isVisible;
        return changed();
    }

    @Override
    public boolean isVisible() {
        return isVisible && (provider == null || !provider.overridesItemVisibility() || provider.isVisible());
    }

    @Override
    public MenuItem setEnabled(boolean isEnabled) {
        this.isEnabled = isEnabled;
        return changed();
    }

    @Override
    public boolean isEnabled() {
        return isEnabled;
    }

    @Override
    public boolean hasSubMenu() {
        return inner != null;
    }

    @Override
    public SubMenu getSubMenu() {
        return inner;
    }

    @Override
    public MenuItem setOnMenuItemClickListener(OnMenuItemClickListener listener) {
        this.listener = listener;
        return this;
    }

    @Override
    public ContextMenu.ContextMenuInfo getMenuInfo() {
        return info;
    }

    @Override
    public void setShowAsAction(int how) {
        this.how = how;
        changed();
    }

    @Override
    public MenuItem setShowAsActionFlags(int how) {
        setShowAsAction(how);
        return this;
    }

    @Override
    public MenuItem setActionView(View view) {
        this.view = view;
        provider = null;
        return changed();
    }

    @Override
    public MenuItem setActionView(int id) {
        return setActionView(LayoutInflater.from(context).inflate(id, new android.widget.LinearLayout(context), false));
    }

    @Override
    public View getActionView() {
        if (view == null && provider != null) {
            view = provider.onCreateActionView(this);
        }
        return view;
    }

    @Override
    public MenuItem setActionProvider(ActionProvider provider) {
        this.provider = provider;
        view = null;
        if (provider != null) {
            provider.setVisibilityListener(isVisible -> changed());
        }
        return changed();
    }

    @Override
    public ActionProvider getActionProvider() {
        return provider;
    }

    @Override
    public boolean expandActionView() {
        if (getActionView() == null || expandListener != null && !expandListener.onMenuItemActionExpand(this)) {
            return false;
        }
        isExpanded = true;
        if (view instanceof android.view.CollapsibleActionView) {
            ((android.view.CollapsibleActionView) view).onActionViewExpanded();
        }
        changed();
        return true;
    }

    @Override
    public boolean collapseActionView() {
        if (!isExpanded || expandListener != null && !expandListener.onMenuItemActionCollapse(this)) {
            return false;
        }
        isExpanded = false;
        if (view instanceof android.view.CollapsibleActionView) {
            ((android.view.CollapsibleActionView) view).onActionViewCollapsed();
        }
        changed();
        return true;
    }

    @Override
    public boolean isActionViewExpanded() {
        return isExpanded;
    }

    @Override
    public MenuItem setOnActionExpandListener(OnActionExpandListener listener) {
        expandListener = listener;
        return this;
    }

    @Override
    public MenuItem setContentDescription(CharSequence text) {
        description = text;
        return this;
    }

    @Override
    public CharSequence getContentDescription() {
        return description;
    }

    @Override
    public MenuItem setTooltipText(CharSequence text) {
        tooltip = text;
        return this;
    }

    @Override
    public CharSequence getTooltipText() {
        return tooltip;
    }
}
