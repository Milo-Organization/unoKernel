package android.view.animation;

public class BounceInterpolator extends BaseInterpolator {
    public BounceInterpolator() {
    }

    public BounceInterpolator(android.content.Context context, android.util.AttributeSet attributes) {
    }

    private static float jump(float time) {
        return time * time * 8;
    }

    @Override
    public float getInterpolation(float share) {
        float time = share * 1.1226f;
        return time < 0.3535f ? jump(time) : time < 0.7408f ? jump(time - 0.54719f) + 0.7f : time < 0.9644f ? jump(
                time - 0.8526f) + 0.9f : jump(time - 1.0435f) + 0.95f;
    }
}
