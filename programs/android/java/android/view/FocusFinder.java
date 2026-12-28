package android.view;

import android.graphics.Rect;
import java.util.ArrayList;
import java.util.List;

/** Finds where the focus goes with the keys. */
public class FocusFinder {
    private static final FocusFinder ONE = new FocusFinder();

    public static FocusFinder getInstance() {
        return ONE;
    }

    private static Rect place(ViewGroup root, View view) {
        Rect area = new Rect();
        view.getFocusedRect(area);
        if (view != root) {
            root.offsetDescendantRectToMyCoords(view, area);
        }
        return area;
    }

    public final View findNextFocus(ViewGroup root, View focused, int direction) {
        View wanted = focused == null ? null : focused.findUserSetNextFocus(root, direction);
        if (wanted != null && wanted.isFocusable()) {
            return wanted;
        }
        ArrayList<View> all = new ArrayList<>();
        root.addFocusables(all, direction);
        return all.isEmpty() ? null : find(root, focused, focused == null ? null : place(root, focused), direction,
                all);
    }

    public View findNextFocusFromRect(ViewGroup root, Rect from, int direction) {
        ArrayList<View> all = new ArrayList<>();
        root.addFocusables(all, direction);
        return all.isEmpty() ? null : find(root, null, from, direction, all);
    }

    private View find(ViewGroup root, View focused, Rect from, int direction, List<View> all) {
        if (direction == View.FOCUS_FORWARD || direction == View.FOCUS_BACKWARD) {
            List<View> sorted = new ArrayList<>(all);
            List<Rect> places = new ArrayList<>();
            for (View view : all) {
                places.add(place(root, view));
            }
            // Row by row, and from left to right in a row.
            sorted.sort((one, two) -> {
                Rect a = places.get(all.indexOf(one));
                Rect b = places.get(all.indexOf(two));
                boolean isSameRow = a.top < b.bottom && b.top < a.bottom;
                return isSameRow ? a.left - b.left : a.top - b.top;
            });
            int at = sorted.indexOf(focused);
            int next = direction == View.FOCUS_FORWARD ? at + 1 : at <= 0 ? sorted.size() - 1 : at - 1;
            return sorted.get(next % sorted.size());
        }
        if (from == null) {
            from = direction == View.FOCUS_DOWN || direction == View.FOCUS_RIGHT ? new Rect(root.getScrollX(),
                    root.getScrollY(), root.getScrollX(), root.getScrollY()) : new Rect(root.getScrollX()
                    + root.getWidth(), root.getScrollY() + root.getHeight(), root.getScrollX() + root.getWidth(),
                    root.getScrollY() + root.getHeight());
        }
        View best = null;
        long least = Long.MAX_VALUE;
        for (View view : all) {
            if (view == focused || view == root) {
                continue;
            }
            long distance = distance(from, place(root, view), direction);
            if (distance >= 0 && distance < least) {
                least = distance;
                best = view;
            }
        }
        return best;
    }

    /** How far it is from one place to another, or -1 if that is not the way. */
    private static long distance(Rect from, Rect to, int direction) {
        long ahead;
        long beside;
        boolean isInLine;
        boolean isVertical = direction == View.FOCUS_UP || direction == View.FOCUS_DOWN;
        switch (direction) {
            case View.FOCUS_LEFT:
                if (to.left >= from.left || to.right > from.right && to.left >= from.left) {
                    return -1;
                }
                ahead = Math.max(0, from.left - to.right);
                break;
            case View.FOCUS_RIGHT:
                if (to.right <= from.right || to.left < from.left) {
                    return -1;
                }
                ahead = Math.max(0, to.left - from.right);
                break;
            case View.FOCUS_UP:
                if (to.top >= from.top || to.bottom > from.bottom) {
                    return -1;
                }
                ahead = Math.max(0, from.top - to.bottom);
                break;
            default:
                if (to.bottom <= from.bottom || to.top < from.top) {
                    return -1;
                }
                ahead = Math.max(0, to.top - from.bottom);
        }
        if (isVertical) {
            isInLine = to.left < from.right && from.left < to.right;
            beside = Math.abs(from.centerX() - to.centerX());
        } else {
            isInLine = to.top < from.bottom && from.top < to.bottom;
            beside = Math.abs(from.centerY() - to.centerY());
        }
        return 13 * ahead * ahead + beside * beside + (isInLine ? 0 : 1L << 40);
    }

    public View findNearestTouchable(ViewGroup root, int x, int y, int direction, int[] distances) {
        return null;
    }
}

