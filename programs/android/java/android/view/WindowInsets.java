package android.view;

import android.graphics.Insets;
import android.graphics.Rect;

/** What parts of its window an app should leave free. Here it has the window for itself. */
public final class WindowInsets {
    public static final WindowInsets CONSUMED = new WindowInsets();

    public static final class Type {
        public static int statusBars() {
            return 1;
        }

        public static int navigationBars() {
            return 2;
        }

        public static int captionBar() {
            return 4;
        }

        public static int ime() {
            return 8;
        }

        public static int systemGestures() {
            return 16;
        }

        public static int mandatorySystemGestures() {
            return 32;
        }

        public static int tappableElement() {
            return 64;
        }

        public static int displayCutout() {
            return 128;
        }

        public static int systemBars() {
            return 7;
        }

        public static int systemOverlays() {
            return 512;
        }
    }

    public static final class Side {
        public static final int LEFT = 1;
        public static final int TOP = 2;
        public static final int RIGHT = 4;
        public static final int BOTTOM = 8;

        public static int all() {
            return 15;
        }
    }

    public static final class Builder {
        public Builder() {
        }

        public Builder(WindowInsets insets) {
        }

        public Builder setSystemWindowInsets(Insets insets) {
            return this;
        }

        public Builder setSystemGestureInsets(Insets insets) {
            return this;
        }

        public Builder setMandatorySystemGestureInsets(Insets insets) {
            return this;
        }

        public Builder setTappableElementInsets(Insets insets) {
            return this;
        }

        public Builder setStableInsets(Insets insets) {
            return this;
        }

        public Builder setInsets(int types, Insets insets) {
            return this;
        }

        public Builder setInsetsIgnoringVisibility(int types, Insets insets) {
            return this;
        }

        public Builder setVisible(int types, boolean isVisible) {
            return this;
        }

        public Builder setDisplayCutout(DisplayCutout cutout) {
            return this;
        }

        public WindowInsets build() {
            return new WindowInsets();
        }
    }

    public WindowInsets() {
    }

    public WindowInsets(WindowInsets other) {
    }

    public Insets getInsets(int types) {
        return Insets.NONE;
    }

    public Insets getInsetsIgnoringVisibility(int types) {
        return Insets.NONE;
    }

    public boolean isVisible(int types) {
        return false;
    }

    public boolean hasInsets() {
        return false;
    }

    public boolean isConsumed() {
        return this == CONSUMED;
    }

    public boolean isRound() {
        return false;
    }

    public DisplayCutout getDisplayCutout() {
        return null;
    }

    public Insets getSystemWindowInsets() {
        return Insets.NONE;
    }

    public Insets getStableInsets() {
        return Insets.NONE;
    }

    public Insets getSystemGestureInsets() {
        return Insets.NONE;
    }

    public Insets getMandatorySystemGestureInsets() {
        return Insets.NONE;
    }

    public Insets getTappableElementInsets() {
        return Insets.NONE;
    }

    public int getSystemWindowInsetLeft() {
        return 0;
    }

    public int getSystemWindowInsetTop() {
        return 0;
    }

    public int getSystemWindowInsetRight() {
        return 0;
    }

    public int getSystemWindowInsetBottom() {
        return 0;
    }

    public boolean hasSystemWindowInsets() {
        return false;
    }

    public int getStableInsetLeft() {
        return 0;
    }

    public int getStableInsetTop() {
        return 0;
    }

    public int getStableInsetRight() {
        return 0;
    }

    public int getStableInsetBottom() {
        return 0;
    }

    public boolean hasStableInsets() {
        return false;
    }

    public WindowInsets consumeSystemWindowInsets() {
        return CONSUMED;
    }

    public WindowInsets consumeStableInsets() {
        return this;
    }

    public WindowInsets consumeDisplayCutout() {
        return this;
    }

    public WindowInsets replaceSystemWindowInsets(int left, int top, int right, int bottom) {
        return this;
    }

    public WindowInsets replaceSystemWindowInsets(Rect insets) {
        return this;
    }

    public WindowInsets inset(int left, int top, int right, int bottom) {
        return this;
    }

    public WindowInsets inset(Insets insets) {
        return this;
    }
}
