package android.view.animation;

public class OvershootInterpolator extends BaseInterpolator {
    private final float tension;

    public OvershootInterpolator() {
        this(2);
    }

    public OvershootInterpolator(float tension) {
        this.tension = tension;
    }

    public OvershootInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.tension, 2));
    }

    @Override
    public float getInterpolation(float share) {
        float back = share - 1;
        return back * back * ((tension + 1) * back + tension) + 1;
    }
}
