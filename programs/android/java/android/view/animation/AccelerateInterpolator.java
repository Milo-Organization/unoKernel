package android.view.animation;

public class AccelerateInterpolator extends BaseInterpolator {
    private final float factor;

    public AccelerateInterpolator() {
        this(1);
    }

    public AccelerateInterpolator(float factor) {
        this.factor = factor;
    }

    public AccelerateInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.factor, 1));
    }

    @Override
    public float getInterpolation(float share) {
        return factor == 1 ? share * share : (float) Math.pow(share, 2 * factor);
    }
}
