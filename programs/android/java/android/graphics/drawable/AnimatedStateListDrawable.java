package android.graphics.drawable;

/** Changes at once, without the pictures between two states. */
public class AnimatedStateListDrawable extends StateListDrawable {
    public void addState(int[] states, Drawable drawable, int id) {
        addState(states, drawable);
    }

    public <T extends Drawable & Animatable> void addTransition(int from, int to, T transition, boolean isReversible) {
    }
}
