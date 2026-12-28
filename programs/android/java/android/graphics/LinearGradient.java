package android.graphics;

public class LinearGradient extends Shader {
    public LinearGradient(float x, float y, float toX, float toY, int[] colors, float[] stops, TileMode tile) {
        numbers = gradient(1, new float[] {x, y, toX, toY}, colors, stops, tile);
    }

    public LinearGradient(float x, float y, float toX, float toY, int from, int to, TileMode tile) {
        this(x, y, toX, toY, new int[] {from, to}, null, tile);
    }

    public LinearGradient(float x, float y, float toX, float toY, long[] colors, float[] stops, TileMode tile) {
        this(x, y, toX, toY, convert(colors), stops, tile);
    }
}
