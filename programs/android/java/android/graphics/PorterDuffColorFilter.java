package android.graphics;

public class PorterDuffColorFilter extends ColorFilter {
    public PorterDuffColorFilter(int color, PorterDuff.Mode mode) {
        numbers = new int[] {1, color, mode.number};
    }
}
