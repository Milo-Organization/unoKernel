package uno;

import android.app.ActionBar;
import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.drawable.Drawable;
import android.view.LayoutInflater;
import android.view.MenuItem;
import android.view.View;
import android.view.Window;
import android.widget.Toolbar;
import java.util.ArrayList;
import java.util.List;

/** The bar at the top of a screen. */
public final class TitleBar extends ActionBar {
    private final Toolbar toolbar;
    private final Window window;
    private final List<OnMenuVisibilityListener> listeners = new ArrayList<>();
    private int options = DISPLAY_SHOW_TITLE;
    private CharSequence title;
    private CharSequence subtitle;
    private View custom;
    private Drawable up;
    private Drawable icon;

    public TitleBar(Toolbar toolbar, Window window) {
        this.toolbar = toolbar;
        this.window = window;
        title = toolbar.getTitle();
        subtitle = toolbar.getSubtitle();
        toolbar.setNavigationOnClickListener(view -> {
            MenuList menu = new MenuList(toolbar.getContext());
            MenuItem home = menu.add(0, android.R.id.home, 0, title);
            if (window.getCallback() != null) {
                window.getCallback().onMenuItemSelected(Window.FEATURE_OPTIONS_PANEL, home);
            }
        });
    }

    public Toolbar toolbar() {
        return toolbar;
    }

    public void setMenu(MenuList menu) {
        toolbar.useMenu(menu);
    }

    public boolean openMenu() {
        return toolbar.showOverflowMenu();
    }

    public void closeMenu() {
        toolbar.hideOverflowMenu();
    }

    private void show(int what) {
        options = what;
        boolean hasTitle = (options & DISPLAY_SHOW_TITLE) != 0;
        toolbar.setTitle(hasTitle ? title : null);
        toolbar.setSubtitle(hasTitle ? subtitle : null);
        toolbar.setNavigationIcon((options & DISPLAY_HOME_AS_UP) != 0 ? up() : null);
        toolbar.setLogo((options & DISPLAY_SHOW_HOME) != 0 ? icon : null);
        if (custom != null) {
            custom.setVisibility((options & DISPLAY_SHOW_CUSTOM) != 0 ? View.VISIBLE : View.GONE);
        }
    }

    private Drawable up() {
        if (up == null) {
            TypedArray values = toolbar.getContext().obtainStyledAttributes(new int[] {
                android.R.attr.homeAsUpIndicator});
            up = values.getDrawable(0);
            values.recycle();
        }
        return up;
    }

    @Override
    public void setCustomView(View view) {
        setCustomView(view, new LayoutParams(-2, -1));
    }

    @Override
    public void setCustomView(View view, LayoutParams params) {
        if (custom != null) {
            toolbar.removeView(custom);
        }
        custom = view;
        if (view != null) {
            Toolbar.LayoutParams inside = new Toolbar.LayoutParams(params.width, params.height);
            inside.gravity = params.gravity;
            toolbar.addView(view, inside);
        }
        show(options);
    }

    @Override
    public void setCustomView(int id) {
        setCustomView(LayoutInflater.from(getThemedContext()).inflate(id, toolbar, false));
    }

    @Override
    public View getCustomView() {
        return custom;
    }

    @Override
    public void setIcon(int id) {
        setIcon(id == 0 ? null : toolbar.getContext().getDrawable(id));
    }

    @Override
    public void setIcon(Drawable icon) {
        this.icon = icon;
        show(options);
    }

    @Override
    public void setLogo(int id) {
        setIcon(id);
    }

    @Override
    public void setLogo(Drawable logo) {
        setIcon(logo);
    }

    @Override
    public void setTitle(CharSequence title) {
        this.title = title;
        show(options);
    }

    @Override
    public void setTitle(int id) {
        setTitle(toolbar.getContext().getText(id));
    }

    @Override
    public CharSequence getTitle() {
        return title;
    }

    @Override
    public void setSubtitle(CharSequence text) {
        subtitle = text;
        show(options);
    }

    @Override
    public void setSubtitle(int id) {
        setSubtitle(toolbar.getContext().getText(id));
    }

    @Override
    public CharSequence getSubtitle() {
        return subtitle;
    }

    @Override
    public void setDisplayOptions(int options) {
        show(options);
    }

    @Override
    public void setDisplayOptions(int options, int mask) {
        show(this.options & ~mask | options & mask);
    }

    @Override
    public int getDisplayOptions() {
        return options;
    }

    @Override
    public void setBackgroundDrawable(Drawable background) {
        toolbar.setBackground(background);
    }

    @Override
    public int getHeight() {
        return toolbar.getHeight();
    }

    @Override
    public void show() {
        toolbar.setVisibility(View.VISIBLE);
    }

    @Override
    public void hide() {
        toolbar.setVisibility(View.GONE);
    }

    @Override
    public boolean isShowing() {
        return toolbar.getVisibility() == View.VISIBLE;
    }

    @Override
    public void addOnMenuVisibilityListener(OnMenuVisibilityListener listener) {
        listeners.add(listener);
    }

    @Override
    public void removeOnMenuVisibilityListener(OnMenuVisibilityListener listener) {
        listeners.remove(listener);
    }

    @Override
    public Context getThemedContext() {
        return toolbar.getContext();
    }

    @Override
    public void setHomeAsUpIndicator(Drawable indicator) {
        up = indicator;
        show(options);
    }

    @Override
    public void setHomeAsUpIndicator(int id) {
        setHomeAsUpIndicator(id == 0 ? null : toolbar.getContext().getDrawable(id));
    }

    @Override
    public void setHomeActionContentDescription(CharSequence text) {
        toolbar.setNavigationContentDescription(text);
    }

    @Override
    public void setHomeActionContentDescription(int id) {
        toolbar.setNavigationContentDescription(id);
    }

    @Override
    public void setElevation(float elevation) {
        toolbar.setElevation(elevation);
    }

    @Override
    public float getElevation() {
        return toolbar.getElevation();
    }
}
