package android.view;

import android.graphics.Rect;

/** Lets a view be touched in a bigger area than its own. */
public class TouchDelegate {
    public static final int ABOVE = 1;
    public static final int BELOW = 2;
    public static final int TO_LEFT = 4;
    public static final int TO_RIGHT = 8;
    private final Rect area;
    private final View view;
    private boolean isTouched;

    public TouchDelegate(Rect area, View view) {
        this.area = area;
        this.view = view;
    }

    public boolean onTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        boolean isInside = area.contains((int) event.getX(), (int) event.getY());
        boolean isMine = action == MotionEvent.ACTION_DOWN ? isInside : isTouched;
        isTouched = isMine && action != MotionEvent.ACTION_UP && action != MotionEvent.ACTION_CANCEL;
        if (!isMine) {
            return false;
        }
        MotionEvent copy = MotionEvent.obtain(event);
        copy.setLocation(isInside ? view.getWidth() / 2f : -100, isInside ? view.getHeight() / 2f : -100);
        return view.dispatchTouchEvent(copy);
    }

    public boolean onTouchExplorationHoverEvent(MotionEvent event) {
        return false;
    }
}
