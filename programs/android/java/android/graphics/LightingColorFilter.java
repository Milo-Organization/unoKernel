package android.graphics;

public class LightingColorFilter extends ColorMatrixColorFilter {
    public LightingColorFilter(int multiply, int add) {
        super(new float[] {Color.red(multiply) / 255f, 0, 0, 0, Color.red(add), 0, Color.green(multiply) / 255f, 0, 0,
            Color.green(add), 0, 0, Color.blue(multiply) / 255f, 0, Color.blue(add), 0, 0, 0, 1, 0});
    }
}
