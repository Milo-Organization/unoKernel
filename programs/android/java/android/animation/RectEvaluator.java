package android.animation;

import android.graphics.Rect;

public class RectEvaluator implements TypeEvaluator<Rect> {
    @Override
    public Rect evaluate(float share, Rect start, Rect end) {
        return new Rect(start.left + (int) ((end.left - start.left) * share), start.top + (int) ((end.top
                - start.top) * share), start.right + (int) ((end.right - start.right) * share), start.bottom
                + (int) ((end.bottom - start.bottom) * share));
    }
}
