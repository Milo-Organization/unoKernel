package android.graphics;

/** An effect for a whole view. Views are drawn without it. */
public final class RenderEffect {
    private RenderEffect() {
    }

    public static RenderEffect createBlurEffect(float across, float down, Shader.TileMode mode) {
        return new RenderEffect();
    }

    public static RenderEffect createBlurEffect(float across, float down, RenderEffect input, Shader.TileMode mode) {
        return new RenderEffect();
    }

    public static RenderEffect createColorFilterEffect(ColorFilter filter) {
        return new RenderEffect();
    }

    public static RenderEffect createColorFilterEffect(ColorFilter filter, RenderEffect input) {
        return new RenderEffect();
    }

    public static RenderEffect createChainEffect(RenderEffect outer, RenderEffect inner) {
        return new RenderEffect();
    }

    public static RenderEffect createOffsetEffect(float across, float down) {
        return new RenderEffect();
    }

    public static RenderEffect createShaderEffect(Shader shader) {
        return new RenderEffect();
    }
}
