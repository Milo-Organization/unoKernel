package android.view;

import android.content.Context;

public class ViewConfiguration {
    private static final ViewConfiguration ONE = new ViewConfiguration();

    public static ViewConfiguration get(Context context) {
        return ONE;
    }

    public static int getScrollBarSize() {
        return 8;
    }

    public int getScaledScrollBarSize() {
        return 8;
    }

    public static int getScrollBarFadeDuration() {
        return 250;
    }

    public static int getScrollDefaultDelay() {
        return 300;
    }

    public static int getFadingEdgeLength() {
        return 12;
    }

    public int getScaledFadingEdgeLength() {
        return 12;
    }

    public static int getPressedStateDuration() {
        return 64;
    }

    public static int getLongPressTimeout() {
        return 500;
    }

    public static int getKeyRepeatTimeout() {
        return 500;
    }

    public static int getKeyRepeatDelay() {
        return 50;
    }

    public static int getTapTimeout() {
        return 100;
    }

    public static int getJumpTapTimeout() {
        return 500;
    }

    public static int getDoubleTapTimeout() {
        return 300;
    }

    public static int getEdgeSlop() {
        return 12;
    }

    public int getScaledEdgeSlop() {
        return 12;
    }

    public static int getTouchSlop() {
        return 8;
    }

    public int getScaledTouchSlop() {
        return 8;
    }

    public int getScaledHoverSlop() {
        return 4;
    }

    public int getScaledPagingTouchSlop() {
        return 16;
    }

    public int getScaledDoubleTapSlop() {
        return 100;
    }

    public static int getWindowTouchSlop() {
        return 16;
    }

    public int getScaledWindowTouchSlop() {
        return 16;
    }

    public static int getMinimumFlingVelocity() {
        return 50;
    }

    public int getScaledMinimumFlingVelocity() {
        return 50;
    }

    public static int getMaximumFlingVelocity() {
        return 8000;
    }

    public int getScaledMaximumFlingVelocity() {
        return 8000;
    }

    public int getScaledMinimumFlingVelocity(int device, int axis, int source) {
        return 50;
    }

    public int getScaledMaximumFlingVelocity(int device, int axis, int source) {
        return 8000;
    }

    public float getScaledHorizontalScrollFactor() {
        return 48;
    }

    public float getScaledVerticalScrollFactor() {
        return 48;
    }

    public static int getMaximumDrawingCacheSize() {
        return 1 << 24;
    }

    public int getScaledMaximumDrawingCacheSize() {
        return 1 << 24;
    }

    public static long getZoomControlsTimeout() {
        return 3000;
    }

    public static long getGlobalActionKeyTimeout() {
        return 500;
    }

    public static float getScrollFriction() {
        return 0.015f;
    }

    public int getScaledOverscrollDistance() {
        return 0;
    }

    public int getScaledOverflingDistance() {
        return 6;
    }

    public static long getDefaultActionModeHideDuration() {
        return 2000;
    }

    public boolean hasPermanentMenuKey() {
        return false;
    }

    public boolean shouldShowMenuShortcutsWhenKeyboardPresent() {
        return true;
    }

    public int getScaledMinimumScalingSpan() {
        return 170;
    }
}
