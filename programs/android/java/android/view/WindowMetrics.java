package android.view;

import android.graphics.Rect;

public final class WindowMetrics {
    private final Rect bounds;

    public WindowMetrics(Rect bounds, WindowInsets insets) {
        this.bounds = bounds;
    }

    public Rect getBounds() {
        return bounds;
    }

    public WindowInsets getWindowInsets() {
        return new WindowInsets();
    }

    public float getDensity() {
        return android.content.res.Resources.getSystem().getDisplayMetrics().density;
    }
}
