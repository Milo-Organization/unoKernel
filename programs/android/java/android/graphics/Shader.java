package android.graphics;

public class Shader {
    public enum TileMode {
        CLAMP, REPEAT, MIRROR, DECAL
    }

    /** What the drawing code gets. The place in the picture comes in at 4 later. */
    int[] numbers;
    private Matrix matrix;

    public boolean getLocalMatrix(Matrix result) {
        result.set(matrix);
        return matrix != null;
    }

    public void setLocalMatrix(Matrix matrix) {
        this.matrix = matrix == null ? null : new Matrix(matrix);
    }

    /** The pixels, if it has some. */
    int[] pixels() {
        return null;
    }

    /** The numbers for a canvas with a matrix. */
    int[] numbers(float[] canvas, int alpha, boolean isSmooth) {
        float[] whole = canvas;
        if (matrix != null) {
            whole = new float[6];
            Matrix.multiply(whole, canvas, matrix.values);
        }
        float[] back = new float[6];
        Matrix.invert(whole, back);
        int[] result = numbers.clone();
        result[1] = alpha;
        for (int i = 0; i < 6; i++) {
            result[4 + i] = Float.floatToRawIntBits(back[i]);
        }
        return result;
    }

    static int[] gradient(int kind, float[] ends, int[] colors, float[] stops, TileMode tile) {
        int count = colors.length;
        if (count < 2) {
            throw new IllegalArgumentException("needs >= 2 number of colors");
        }
        int[] numbers = new int[15 + 2 * count];
        numbers[0] = kind;
        numbers[2] = tile.ordinal();
        for (int i = 0; i < 4; i++) {
            numbers[10 + i] = Float.floatToRawIntBits(ends[i]);
        }
        numbers[14] = count;
        for (int i = 0; i < count; i++) {
            numbers[15 + i] = colors[i];
            numbers[15 + count + i] = Float.floatToRawIntBits(stops == null ? i / (count - 1f) : stops[i]);
        }
        return numbers;
    }

    static int[] convert(long[] colors) {
        int[] result = new int[colors.length];
        for (int i = 0; i < result.length; i++) {
            result[i] = (int) (colors[i] >>> 32);
        }
        return result;
    }
}
