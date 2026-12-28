package android.text.method;

import android.text.Spannable;
import android.view.MotionEvent;
import android.widget.TextView;

public class ScrollingMovementMethod extends BaseMovementMethod {
    private static final ScrollingMovementMethod ONE = new ScrollingMovementMethod();
    private float lastY;

    public static MovementMethod getInstance() {
        return ONE;
    }

    /** Moves the text, but not further than there is some. */
    static void scroll(TextView view, float by) {
        int room = view.getHeight() - view.getCompoundPaddingTop() - view.getCompoundPaddingBottom();
        int most = Math.max(0, (view.getLayout() == null ? 0 : view.getLayout().getHeight()) - room);
        view.scrollTo(view.getScrollX(), Math.max(0, Math.min(most, view.getScrollY() + Math.round(by))));
    }

    @Override
    public boolean onTouchEvent(TextView view, Spannable text, MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_MOVE) {
            scroll(view, lastY - event.getY());
        }
        lastY = event.getY();
        return true;
    }

    @Override
    public boolean onGenericMotionEvent(TextView view, Spannable text, MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_SCROLL) {
            scroll(view, -event.getAxisValue(MotionEvent.AXIS_VSCROLL) * 48);
            return true;
        }
        return false;
    }
}
