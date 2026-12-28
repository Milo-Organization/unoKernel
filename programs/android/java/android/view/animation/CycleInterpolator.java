package android.view.animation;

public class CycleInterpolator extends BaseInterpolator {
    private final float cycles;

    public CycleInterpolator(float cycles) {
        this.cycles = cycles;
    }

    public CycleInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.cycles, 1));
    }

    @Override
    public float getInterpolation(float share) {
        return (float) Math.sin(2 * cycles * Math.PI * share);
    }
}
