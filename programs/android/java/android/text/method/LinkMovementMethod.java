package android.text.method;

import android.text.Layout;
import android.text.Spannable;
import android.text.style.ClickableSpan;
import android.view.MotionEvent;
import android.widget.TextView;

public class LinkMovementMethod extends ScrollingMovementMethod {
    private static final LinkMovementMethod ONE = new LinkMovementMethod();

    public static MovementMethod getInstance() {
        return ONE;
    }

    @Override
    public boolean onTouchEvent(TextView view, Spannable text, MotionEvent event) {
        int action = event.getAction();
        Layout layout = view.getLayout();
        if (layout != null && (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_DOWN)) {
            int x = (int) event.getX() - view.getTotalPaddingLeft() + view.getScrollX();
            int y = (int) event.getY() - view.getTotalPaddingTop() + view.getScrollY();
            int line = layout.getLineForVertical(y);
            if (x >= layout.getLineLeft(line) && x <= layout.getLineRight(line)) {
                int place = layout.getOffsetForHorizontal(line, x);
                ClickableSpan[] links = text.getSpans(place, place, ClickableSpan.class);
                if (links.length > 0) {
                    if (action == MotionEvent.ACTION_UP) {
                        links[0].onClick(view);
                    }
                    return true;
                }
            }
        }
        return super.onTouchEvent(view, text, event);
    }
}
