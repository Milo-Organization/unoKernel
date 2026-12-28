package android.view;

/** Screens of computers have none, so nothing ever makes one. */
public final class DisplayCutout {
    private DisplayCutout() {
    }

    public int getSafeInsetLeft() {
        return 0;
    }

    public int getSafeInsetTop() {
        return 0;
    }

    public int getSafeInsetRight() {
        return 0;
    }

    public int getSafeInsetBottom() {
        return 0;
    }

    public java.util.List<android.graphics.Rect> getBoundingRects() {
        return new java.util.ArrayList<>();
    }
}
