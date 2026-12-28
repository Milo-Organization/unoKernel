package android.graphics;

public class BitmapShader extends Shader {
    private final Bitmap bitmap;

    public BitmapShader(Bitmap bitmap, TileMode tileX, TileMode tileY) {
        this.bitmap = bitmap;
        numbers = new int[] {4, 255, tileX.ordinal(), tileY.ordinal(), 0, 0, 0, 0, 0, 0, bitmap.width, bitmap.height,
            1};
    }

    @Override
    int[] pixels() {
        return bitmap.pixels;
    }

    @Override
    int[] numbers(float[] canvas, int alpha, boolean isSmooth) {
        int[] result = super.numbers(canvas, alpha, isSmooth);
        result[12] = isSmooth ? 1 : 0;
        return result;
    }
}
