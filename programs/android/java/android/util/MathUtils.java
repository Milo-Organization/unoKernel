package android.util;

public final class MathUtils {
    private MathUtils() {
    }

    public static float constrain(float value, float low, float high) {
        return value < low ? low : value > high ? high : value;
    }

    public static int constrain(int value, int low, int high) {
        return value < low ? low : value > high ? high : value;
    }

    public static float lerp(float from, float to, float share) {
        return from + (to - from) * share;
    }
}
