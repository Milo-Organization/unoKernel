package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

/** Goes on to its next view after some time. */
public class ViewFlipper extends ViewAnimator {
    private int time = 3000;
    private boolean startsAlone;
    private boolean isFlipping;
    private final Runnable flip = this::flip;

    public ViewFlipper(Context context) {
        this(context, null);
    }

    public ViewFlipper(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.flipInterval,
            android.R.attr.autoStart});
        time = values.getInt(0, 3000);
        startsAlone = values.getBoolean(1, false);
        values.recycle();
    }

    private void flip() {
        if (isFlipping && isAttachedToWindow()) {
            if (isShown()) {
                showNext();
            }
            postDelayed(flip, time);
        }
    }

    @Override
    protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        if (startsAlone || isFlipping) {
            startFlipping();
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        removeCallbacks(flip);
    }

    public void setFlipInterval(int milliseconds) {
        time = milliseconds;
    }

    public int getFlipInterval() {
        return time;
    }

    public void startFlipping() {
        isFlipping = true;
        removeCallbacks(flip);
        postDelayed(flip, time);
    }

    public void stopFlipping() {
        isFlipping = false;
        removeCallbacks(flip);
    }

    public boolean isFlipping() {
        return isFlipping;
    }

    public void setAutoStart(boolean isOn) {
        startsAlone = isOn;
    }

    public boolean isAutoStart() {
        return startsAlone;
    }
}
