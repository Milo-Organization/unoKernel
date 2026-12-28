package android.view.animation;

public class LayoutAnimationController {
    /** Which of the children a view is. */
    public static class AnimationParameters {
        public int count;
        public int index;
    }

    private final Animation animation;
    private final float delay;

    public LayoutAnimationController(Animation animation) {
        this(animation, 0.5f);
    }

    public LayoutAnimationController(Animation animation, float delay) {
        this.animation = animation;
        this.delay = delay;
    }

    public Animation getAnimation() {
        return animation;
    }

    public float getDelay() {
        return delay;
    }

    public void setOrder(int order) {
    }

    public void start() {
    }
}
