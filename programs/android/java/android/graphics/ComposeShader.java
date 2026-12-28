package android.graphics;

/** Only the second one of both gets drawn here. */
public class ComposeShader extends Shader {
    private final Shader main;

    public ComposeShader(Shader below, Shader above, PorterDuff.Mode mode) {
        main = above;
    }

    public ComposeShader(Shader below, Shader above, Xfermode mode) {
        main = above;
    }

    public ComposeShader(Shader below, Shader above, BlendMode mode) {
        main = above;
    }

    @Override
    int[] pixels() {
        return main.pixels();
    }

    @Override
    int[] numbers(float[] canvas, int alpha, boolean isSmooth) {
        return main.numbers(canvas, alpha, isSmooth);
    }
}
