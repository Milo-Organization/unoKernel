package android.app;

import android.content.Context;
import android.graphics.drawable.Drawable;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;

public abstract class ActionBar {
    public static final int DISPLAY_HOME_AS_UP = 4;
    public static final int DISPLAY_SHOW_CUSTOM = 16;
    public static final int DISPLAY_SHOW_HOME = 2;
    public static final int DISPLAY_SHOW_TITLE = 8;
    public static final int DISPLAY_USE_LOGO = 1;
    public static final int NAVIGATION_MODE_LIST = 1;
    public static final int NAVIGATION_MODE_STANDARD = 0;
    public static final int NAVIGATION_MODE_TABS = 2;

    public interface OnMenuVisibilityListener {
        void onMenuVisibilityChanged(boolean isVisible);
    }

    public interface OnNavigationListener {
        boolean onNavigationItemSelected(int place, long id);
    }

    public static class LayoutParams extends ViewGroup.MarginLayoutParams {
        public int gravity = android.view.Gravity.CENTER_VERTICAL | android.view.Gravity.START;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
        }

        public LayoutParams(int width, int height) {
            super(width, height);
        }

        public LayoutParams(int width, int height, int gravity) {
            super(width, height);
            this.gravity = gravity;
        }

        public LayoutParams(int gravity) {
            this(WRAP_CONTENT, MATCH_PARENT, gravity);
        }

        public LayoutParams(LayoutParams other) {
            super(other);
            gravity = other.gravity;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }
    }

    public abstract void setCustomView(View view);

    public abstract void setCustomView(View view, LayoutParams params);

    public abstract void setCustomView(int id);

    public abstract void setIcon(int id);

    public abstract void setIcon(Drawable icon);

    public abstract void setLogo(int id);

    public abstract void setLogo(Drawable logo);

    public abstract void setTitle(CharSequence title);

    public abstract void setTitle(int id);

    public abstract void setSubtitle(CharSequence text);

    public abstract void setSubtitle(int id);

    public abstract void setDisplayOptions(int options);

    public abstract void setDisplayOptions(int options, int mask);

    public void setDisplayUseLogoEnabled(boolean isOn) {
        setDisplayOptions(isOn ? DISPLAY_USE_LOGO : 0, DISPLAY_USE_LOGO);
    }

    public void setDisplayShowHomeEnabled(boolean isOn) {
        setDisplayOptions(isOn ? DISPLAY_SHOW_HOME : 0, DISPLAY_SHOW_HOME);
    }

    public void setDisplayHomeAsUpEnabled(boolean isOn) {
        setDisplayOptions(isOn ? DISPLAY_HOME_AS_UP : 0, DISPLAY_HOME_AS_UP);
    }

    public void setDisplayShowTitleEnabled(boolean isOn) {
        setDisplayOptions(isOn ? DISPLAY_SHOW_TITLE : 0, DISPLAY_SHOW_TITLE);
    }

    public void setDisplayShowCustomEnabled(boolean isOn) {
        setDisplayOptions(isOn ? DISPLAY_SHOW_CUSTOM : 0, DISPLAY_SHOW_CUSTOM);
    }

    public void setHomeButtonEnabled(boolean isOn) {
    }

    public abstract void setBackgroundDrawable(Drawable background);

    public void setStackedBackgroundDrawable(Drawable background) {
    }

    public void setSplitBackgroundDrawable(Drawable background) {
    }

    public abstract View getCustomView();

    public abstract CharSequence getTitle();

    public abstract CharSequence getSubtitle();

    public abstract int getDisplayOptions();

    public int getNavigationMode() {
        return NAVIGATION_MODE_STANDARD;
    }

    public void setNavigationMode(int mode) {
    }

    public int getTabCount() {
        return 0;
    }

    public abstract int getHeight();

    public abstract void show();

    public abstract void hide();

    public abstract boolean isShowing();

    public abstract void addOnMenuVisibilityListener(OnMenuVisibilityListener listener);

    public abstract void removeOnMenuVisibilityListener(OnMenuVisibilityListener listener);

    public Context getThemedContext() {
        return null;
    }

    public void setHomeAsUpIndicator(Drawable indicator) {
    }

    public void setHomeAsUpIndicator(int id) {
    }

    public void setHomeActionContentDescription(CharSequence text) {
    }

    public void setHomeActionContentDescription(int id) {
    }

    public void setHideOnContentScrollEnabled(boolean isOn) {
    }

    public boolean isHideOnContentScrollEnabled() {
        return false;
    }

    public int getHideOffset() {
        return 0;
    }

    public void setHideOffset(int offset) {
    }

    public void setElevation(float elevation) {
    }

    public float getElevation() {
        return 0;
    }
}

