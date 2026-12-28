package android.graphics;

public class ColorMatrixColorFilter extends ColorFilter {
    public ColorMatrixColorFilter(ColorMatrix matrix) {
        this(matrix.getArray());
    }

    public ColorMatrixColorFilter(float[] matrix) {
        numbers = new int[21];
        numbers[0] = 2;
        for (int i = 0; i < 20; i++) {
            numbers[i + 1] = Float.floatToRawIntBits(matrix[i]);
        }
    }
}
