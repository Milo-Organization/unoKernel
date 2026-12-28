package android.view.animation;

public class LinearInterpolator extends BaseInterpolator {
    public LinearInterpolator() {
    }

    public LinearInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
    }

    @Override
    public float getInterpolation(float share) {
        return share;
    }
}
