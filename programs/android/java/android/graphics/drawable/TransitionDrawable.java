package android.graphics.drawable;

import android.graphics.Canvas;
import android.os.SystemClock;

/** Fades from the first layer to the second one. */
public class TransitionDrawable extends LayerDrawable {
    private long start;
    private int time;
    private float from;
    private float to;
    private float place;
    private boolean isCrossing;

    TransitionDrawable() {
    }

    public TransitionDrawable(Drawable[] layers) {
        super(layers);
    }

    private void go(float to, int time) {
        from = place;
        this.to = to;
        this.time = time;
        start = SystemClock.uptimeMillis();
        invalidateSelf();
    }

    public void startTransition(int time) {
        place = 0;
        go(1, time);
    }

    public void reverseTransition(int time) {
        go(to == 1 ? 0 : 1, time);
    }

    public void resetTransition() {
        place = 0;
        go(0, 0);
    }

    public void setCrossFadeEnabled(boolean isOn) {
        isCrossing = isOn;
    }

    public boolean isCrossFadeEnabled() {
        return isCrossing;
    }

    @Override
    public void draw(Canvas canvas) {
        float share = time == 0 ? 1 : Math.min(1, (SystemClock.uptimeMillis() - start) / (float) time);
        place = from + (to - from) * share;
        Drawable first = getDrawable(0);
        Drawable second = getNumberOfLayers() > 1 ? getDrawable(1) : null;
        if (!isCrossing || place < 1) {
            first.setAlpha(isCrossing ? Math.round(255 * (1 - place)) : 255);
            first.draw(canvas);
            first.setAlpha(255);
        }
        if (second != null && place > 0) {
            second.setAlpha(Math.round(255 * place));
            second.draw(canvas);
            second.setAlpha(255);
        }
        if (share < 1) {
            invalidateSelf();
        }
    }
}
