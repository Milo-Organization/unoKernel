package android.graphics;

public class RadialGradient extends Shader {
    public RadialGradient(float x, float y, float radius, int[] colors, float[] stops, TileMode tile) {
        if (radius <= 0) {
            throw new IllegalArgumentException("radius must be > 0");
        }
        numbers = gradient(2, new float[] {x, y, radius, 0}, colors, stops, tile);
    }

    public RadialGradient(float x, float y, float radius, int from, int to, TileMode tile) {
        this(x, y, radius, new int[] {from, to}, null, tile);
    }

    public RadialGradient(float x, float y, float radius, long[] colors, float[] stops, TileMode tile) {
        this(x, y, radius, convert(colors), stops, tile);
    }
}
