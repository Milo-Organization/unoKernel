package android.view;

import android.graphics.Rect;

public class Gravity {
    public static final int AXIS_CLIP = 8;
    public static final int AXIS_PULL_AFTER = 4;
    public static final int AXIS_PULL_BEFORE = 2;
    public static final int AXIS_SPECIFIED = 1;
    public static final int AXIS_X_SHIFT = 0;
    public static final int AXIS_Y_SHIFT = 4;
    public static final int BOTTOM = 80;
    public static final int CENTER = 17;
    public static final int CENTER_HORIZONTAL = 1;
    public static final int CENTER_VERTICAL = 16;
    public static final int CLIP_HORIZONTAL = 8;
    public static final int CLIP_VERTICAL = 128;
    public static final int DISPLAY_CLIP_HORIZONTAL = 16777216;
    public static final int DISPLAY_CLIP_VERTICAL = 268435456;
    public static final int END = 8388613;
    public static final int FILL = 119;
    public static final int FILL_HORIZONTAL = 7;
    public static final int FILL_VERTICAL = 112;
    public static final int HORIZONTAL_GRAVITY_MASK = 7;
    public static final int LEFT = 3;
    public static final int NO_GRAVITY = 0;
    public static final int RELATIVE_HORIZONTAL_GRAVITY_MASK = 8388615;
    public static final int RELATIVE_LAYOUT_DIRECTION = 8388608;
    public static final int RIGHT = 5;
    public static final int START = 8388611;
    public static final int TOP = 48;
    public static final int VERTICAL_GRAVITY_MASK = 112;

    public static void apply(int gravity, int width, int height, Rect container, Rect result) {
        apply(gravity, width, height, container, 0, 0, result);
    }

    public static void apply(int gravity, int width, int height, Rect container, Rect result, int direction) {
        apply(getAbsoluteGravity(gravity, direction), width, height, container, 0, 0, result);
    }

    public static void apply(int gravity, int width, int height, Rect container, int x, int y, Rect result,
            int direction) {
        apply(getAbsoluteGravity(gravity, direction), width, height, container, x, y, result);
    }

    public static void apply(int gravity, int width, int height, Rect container, int x, int y, Rect result) {
        boolean clipsX = (gravity & AXIS_CLIP) == AXIS_CLIP;
        boolean clipsY = (gravity >> AXIS_Y_SHIFT & AXIS_CLIP) == AXIS_CLIP;
        int[] place = side(gravity >> AXIS_X_SHIFT, width, container.left, container.right, x, clipsX);
        result.left = place[0];
        result.right = place[1];
        place = side(gravity >> AXIS_Y_SHIFT, height, container.top, container.bottom, y, clipsY);
        result.top = place[0];
        result.bottom = place[1];
    }

    private static int[] side(int gravity, int size, int start, int end, int shift, boolean clips) {
        int from;
        switch (gravity & (AXIS_PULL_BEFORE | AXIS_PULL_AFTER)) {
            case 0:
                from = start + (end - start - size) / 2 + shift;
                break;
            case AXIS_PULL_BEFORE:
                from = start + shift;
                break;
            case AXIS_PULL_AFTER:
                from = end - size - shift;
                break;
            default:
                return new int[] {start + shift, end + shift};
        }
        int to = from + size;
        return clips ? new int[] {Math.max(from, start), Math.min(to, end)} : new int[] {from, to};
    }

    public static void applyDisplay(int gravity, Rect display, Rect result) {
        result.offset(Math.max(0, display.left - result.left) + Math.min(0, display.right - result.right), Math.max(0,
                display.top - result.top) + Math.min(0, display.bottom - result.bottom));
    }

    public static boolean isVertical(int gravity) {
        return gravity > 0 && (gravity & VERTICAL_GRAVITY_MASK) != 0;
    }

    public static boolean isHorizontal(int gravity) {
        return gravity > 0 && (gravity & RELATIVE_HORIZONTAL_GRAVITY_MASK) != 0;
    }

    /** Turns start and end into left and right. */
    public static int getAbsoluteGravity(int gravity, int direction) {
        if ((gravity & RELATIVE_LAYOUT_DIRECTION) == 0) {
            return gravity;
        }
        int result = gravity & ~RELATIVE_LAYOUT_DIRECTION;
        int side = result & HORIZONTAL_GRAVITY_MASK;
        if (direction == 1 && (side == LEFT || side == RIGHT)) {
            result = result & ~HORIZONTAL_GRAVITY_MASK | (side == LEFT ? RIGHT : LEFT);
        }
        return result;
    }
}
