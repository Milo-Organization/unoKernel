package android.text.method;

import android.text.Spannable;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.widget.TextView;

public interface MovementMethod {
    void initialize(TextView view, Spannable text);

    boolean onKeyDown(TextView view, Spannable text, int code, KeyEvent event);

    boolean onKeyUp(TextView view, Spannable text, int code, KeyEvent event);

    boolean onKeyOther(TextView view, Spannable text, KeyEvent event);

    void onTakeFocus(TextView view, Spannable text, int direction);

    boolean onTrackballEvent(TextView view, Spannable text, MotionEvent event);

    boolean onTouchEvent(TextView view, Spannable text, MotionEvent event);

    boolean onGenericMotionEvent(TextView view, Spannable text, MotionEvent event);

    boolean canSelectArbitrarily();
}
