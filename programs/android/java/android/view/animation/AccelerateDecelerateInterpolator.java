package android.view.animation;

public class AccelerateDecelerateInterpolator extends BaseInterpolator {
    public AccelerateDecelerateInterpolator() {
    }

    public AccelerateDecelerateInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
    }

    @Override
    public float getInterpolation(float share) {
        return (float) (Math.cos((share + 1) * Math.PI) / 2) + 0.5f;
    }
}
