package uno;

import android.content.Context;
import android.graphics.Rect;
import android.util.TypedValue;
import android.view.ActionMode;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.Window;
import android.widget.FrameLayout;

/** The outermost view of a screen or a dialog. It asks the app first before the views in it hear of anything. */
public final class Frame extends FrameLayout {
    private final Window window;
    private TypedValue leastWide;
    private TypedValue leastHigh;

    public Frame(Context context, Window window) {
        super(context);
        this.window = window;
    }

    public Window window() {
        return window;
    }

    public Window.Callback callback() {
        return window.getCallback();
    }

    /** How wide a dialog is at least, if the window is wide or if it is high. */
    public void setLeast(TypedValue wide, TypedValue high) {
        leastWide = wide;
        leastHigh = high;
    }

    @Override
    protected void onMeasure(int width, int height) {
        int most = MeasureSpec.getSize(width);
        super.onMeasure(width, height);
        TypedValue least = Stage.get().width() > Stage.get().height() ? leastWide : leastHigh;
        if (least == null || MeasureSpec.getMode(width) == MeasureSpec.EXACTLY) {
            return;
        }
        int size = least.type == TypedValue.TYPE_DIMENSION ? (int) least.getDimension(getResources()
                .getDisplayMetrics()) : (int) least.getFraction(most, most);
        if (least.type == TypedValue.TYPE_FRACTION || least.type == TypedValue.TYPE_DIMENSION) {
            // It would be too much on a big screen.
            size = Math.min(Math.min(size, most), 560);
            if (getMeasuredWidth() < size) {
                super.onMeasure(MeasureSpec.makeMeasureSpec(size, MeasureSpec.EXACTLY), height);
            }
        }
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (callback() != null ? callback().dispatchKeyEvent(event) : super.dispatchKeyEvent(event)) {
            return true;
        }
        return event.getAction() == KeyEvent.ACTION_DOWN ? window.keyDown(event) : window.keyUp(event);
    }

    @Override
    public boolean dispatchKeyShortcutEvent(KeyEvent event) {
        return callback() != null && callback().dispatchKeyShortcutEvent(event) || super.dispatchKeyShortcutEvent(
                event);
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        return callback() != null ? callback().dispatchTouchEvent(event) : super.dispatchTouchEvent(event);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent event) {
        return callback() != null ? callback().dispatchGenericMotionEvent(event) : super.dispatchGenericMotionEvent(
                event);
    }

    public boolean superKey(KeyEvent event) {
        return super.dispatchKeyEvent(event);
    }

    public boolean superShortcut(KeyEvent event) {
        return super.dispatchKeyShortcutEvent(event);
    }

    public boolean superTouch(MotionEvent event) {
        return super.dispatchTouchEvent(event);
    }

    public boolean superMotion(MotionEvent event) {
        return super.dispatchGenericMotionEvent(event);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (callback() != null) {
            callback().onWindowFocusChanged(hasFocus);
        }
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        if (callback() != null) {
            callback().onAttachedToWindow();
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        if (callback() != null) {
            callback().onDetachedFromWindow();
        }
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback) {
        return startActionModeForChild(child, callback, ActionMode.TYPE_PRIMARY);
    }

    @Override
    public ActionMode startActionModeForChild(View child, ActionMode.Callback callback, int type) {
        ActionMode mode = callback() == null ? null : callback().onWindowStartingActionMode(callback, type);
        return mode != null ? mode : window.startMode(callback, type);
    }

    @Override
    public ActionMode startActionMode(ActionMode.Callback callback) {
        return startActionModeForChild(this, callback);
    }

    @Override
    public ActionMode startActionMode(ActionMode.Callback callback, int type) {
        return startActionModeForChild(this, callback, type);
    }

    /** Whether a place is outside, with a little more room than the frame has. */
    public boolean isOutside(MotionEvent event) {
        Rect inside = new Rect(-4, -4, getWidth() + 4, getHeight() + 4);
        return !inside.contains((int) event.getX(), (int) event.getY());
    }
}
