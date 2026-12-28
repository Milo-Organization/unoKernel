package android.view;

import android.graphics.Rect;

public abstract class ActionMode {
    public static final int TYPE_PRIMARY = 0;
    public static final int TYPE_FLOATING = 1;
    public static final int DEFAULT_HIDE_DURATION = -1;

    public interface Callback {
        boolean onCreateActionMode(ActionMode mode, Menu menu);

        boolean onPrepareActionMode(ActionMode mode, Menu menu);

        boolean onActionItemClicked(ActionMode mode, MenuItem item);

        void onDestroyActionMode(ActionMode mode);
    }

    public abstract static class Callback2 implements Callback {
        public void onGetContentRect(ActionMode mode, View view, Rect result) {
            result.set(0, 0, view.getWidth(), view.getHeight());
        }
    }

    private Object tag;
    private boolean isTitleOptional;
    private int type = TYPE_PRIMARY;

    public void setTag(Object tag) {
        this.tag = tag;
    }

    public Object getTag() {
        return tag;
    }

    public abstract void setTitle(CharSequence title);

    public abstract void setTitle(int id);

    public abstract void setSubtitle(CharSequence text);

    public abstract void setSubtitle(int id);

    public void setTitleOptionalHint(boolean isOptional) {
        isTitleOptional = isOptional;
    }

    public boolean getTitleOptionalHint() {
        return isTitleOptional;
    }

    public boolean isTitleOptional() {
        return false;
    }

    public abstract void setCustomView(View view);

    public void setType(int type) {
        this.type = type;
    }

    public int getType() {
        return type;
    }

    public abstract void invalidate();

    public void invalidateContentRect() {
    }

    public void hide(long duration) {
    }

    public abstract void finish();

    public abstract Menu getMenu();

    public abstract CharSequence getTitle();

    public abstract CharSequence getSubtitle();

    public abstract View getCustomView();

    public abstract MenuInflater getMenuInflater();

    public void onWindowFocusChanged(boolean hasFocus) {
    }
}
