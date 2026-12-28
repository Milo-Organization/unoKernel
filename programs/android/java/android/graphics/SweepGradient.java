package android.graphics;

public class SweepGradient extends Shader {
    public SweepGradient(float x, float y, int[] colors, float[] stops) {
        numbers = gradient(3, new float[] {x, y, 0, 0}, colors, stops, TileMode.CLAMP);
    }

    public SweepGradient(float x, float y, int from, int to) {
        this(x, y, new int[] {from, to}, null);
    }

    public SweepGradient(float x, float y, long[] colors, float[] stops) {
        this(x, y, convert(colors), stops);
    }
}
