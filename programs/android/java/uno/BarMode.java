package uno;

import android.content.Context;
import android.view.ActionMode;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.View;
import android.widget.Toolbar;

/** A bar that is there while something is selected. */
public final class BarMode extends ActionMode {
    private final Context context;
    private final Callback callback;
    private final Runnable onEnd;
    private final MenuList menu;
    private final Toolbar bar;
    private View custom;
    private boolean isOver;

    public BarMode(Context context, Callback callback, Runnable onEnd) {
        this.context = context;
        this.callback = callback;
        this.onEnd = onEnd;
        menu = new MenuList(context);
        menu.setListener(item -> callback.onActionItemClicked(this, item));
        bar = new Toolbar(context, null, android.R.attr.actionBarStyle);
        bar.setNavigationIcon(uno.R.drawable.look_close);
        bar.setNavigationOnClickListener(view -> finish());
    }

    public boolean begin() {
        if (!callback.onCreateActionMode(this, menu)) {
            return false;
        }
        callback.onPrepareActionMode(this, menu);
        bar.useMenu(menu);
        return true;
    }

    public Toolbar bar() {
        return bar;
    }

    @Override
    public void setTitle(CharSequence title) {
        bar.setTitle(title);
    }

    @Override
    public void setTitle(int id) {
        bar.setTitle(id);
    }

    @Override
    public void setSubtitle(CharSequence text) {
        bar.setSubtitle(text);
    }

    @Override
    public void setSubtitle(int id) {
        bar.setSubtitle(id);
    }

    @Override
    public void setCustomView(View view) {
        if (custom != null) {
            bar.removeView(custom);
        }
        custom = view;
        if (view != null) {
            bar.addView(view);
        }
    }

    @Override
    public void invalidate() {
        callback.onPrepareActionMode(this, menu);
        menu.changed();
    }

    @Override
    public void finish() {
        if (!isOver) {
            isOver = true;
            callback.onDestroyActionMode(this);
            android.view.ViewParent parent = bar.getParent();
            if (parent instanceof android.view.ViewGroup) {
                ((android.view.ViewGroup) parent).removeView(bar);
            }
            onEnd.run();
        }
    }

    @Override
    public Menu getMenu() {
        return menu;
    }

    @Override
    public CharSequence getTitle() {
        return bar.getTitle();
    }

    @Override
    public CharSequence getSubtitle() {
        return bar.getSubtitle();
    }

    @Override
    public View getCustomView() {
        return custom;
    }

    @Override
    public MenuInflater getMenuInflater() {
        return new MenuInflater(context);
    }
}
