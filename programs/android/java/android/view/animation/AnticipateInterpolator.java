package android.view.animation;

public class AnticipateInterpolator extends BaseInterpolator {
    private final float tension;

    public AnticipateInterpolator() {
        this(2);
    }

    public AnticipateInterpolator(float tension) {
        this.tension = tension;
    }

    public AnticipateInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
        this(AnimationUtils.number(context, attributes, android.R.attr.tension, 2));
    }

    @Override
    public float getInterpolation(float share) {
        return share * share * ((tension + 1) * share - tension);
    }
}
