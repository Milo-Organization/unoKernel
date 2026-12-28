package android.text.method;

import android.text.Spannable;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.widget.TextView;

public class BaseMovementMethod implements MovementMethod {
    @Override
    public void initialize(TextView view, Spannable text) {
    }

    @Override
    public boolean onKeyDown(TextView view, Spannable text, int code, KeyEvent event) {
        return false;
    }

    @Override
    public boolean onKeyUp(TextView view, Spannable text, int code, KeyEvent event) {
        return false;
    }

    @Override
    public boolean onKeyOther(TextView view, Spannable text, KeyEvent event) {
        return false;
    }

    @Override
    public void onTakeFocus(TextView view, Spannable text, int direction) {
    }

    @Override
    public boolean onTrackballEvent(TextView view, Spannable text, MotionEvent event) {
        return false;
    }

    @Override
    public boolean onTouchEvent(TextView view, Spannable text, MotionEvent event) {
        return false;
    }

    @Override
    public boolean onGenericMotionEvent(TextView view, Spannable text, MotionEvent event) {
        return false;
    }

    @Override
    public boolean canSelectArbitrarily() {
        return false;
    }
}
