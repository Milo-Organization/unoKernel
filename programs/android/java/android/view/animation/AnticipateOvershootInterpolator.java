package android.view.animation;

public class AnticipateOvershootInterpolator extends BaseInterpolator {
    private final float tension;

    public AnticipateOvershootInterpolator() {
        this(2, 1.5f);
    }

    public AnticipateOvershootInterpolator(float tension) {
        this(tension, 1.5f);
    }

    public AnticipateOvershootInterpolator(float tension, float more) {
        this.tension = tension * more;
    }

    public AnticipateOvershootInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.tension, 2), AnimationUtils.number(context,
                attributes, android.R.attr.extraTension, 1.5f));
    }

    @Override
    public float getInterpolation(float share) {
        if (share < 0.5f) {
            float twice = share * 2;
            return 0.5f * twice * twice * ((tension + 1) * twice - tension);
        }
        float back = share * 2 - 2;
        return 0.5f * (back * back * ((tension + 1) * back + tension) + 2);
    }
}
