package android.graphics;

public final class BlendModeColorFilter extends ColorFilter {
    private final BlendMode mode;

    public BlendModeColorFilter(int color, BlendMode mode) {
        numbers = new int[] {1, color, mode.number};
        this.mode = mode;
    }

    public int getColor() {
        return numbers[1];
    }

    public BlendMode getMode() {
        return mode;
    }
}
