package android.view.animation;

public class DecelerateInterpolator extends BaseInterpolator {
    private final float factor;

    public DecelerateInterpolator() {
        this(1);
    }

    public DecelerateInterpolator(float factor) {
        this.factor = factor;
    }

    public DecelerateInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.factor, 1));
    }

    @Override
    public float getInterpolation(float share) {
        float rest = 1 - share;
        return factor == 1 ? 1 - rest * rest : (float) (1 - Math.pow(rest, 2 * factor));
    }
}
