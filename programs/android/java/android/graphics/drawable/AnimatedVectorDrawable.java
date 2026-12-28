package android.graphics.drawable;

import android.animation.Animator;
import android.animation.AnimatorInflater;
import android.animation.AnimatorListenerAdapter;
import android.animation.AnimatorSet;
import android.animation.ObjectAnimator;
import android.animation.ValueAnimator;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class AnimatedVectorDrawable extends DrawableWrapper implements Animatable2 {
    private List<Animator> animators = new ArrayList<>();
    private List<String> targets = new ArrayList<>();
    private List<AnimationCallback> callbacks = new ArrayList<>();
    private AnimatorSet running;

    public AnimatedVectorDrawable() {
        super(null);
    }

    @Override
    protected Drawable copy() {
        AnimatedVectorDrawable copy = (AnimatedVectorDrawable) super.copy();
        copy.animators = new ArrayList<>();
        copy.callbacks = new ArrayList<>();
        copy.running = null;
        for (int i = 0; i < animators.size(); i++) {
            Animator animator = animators.get(i).clone();
            copy.aim(animator, targets.get(i));
            copy.animators.add(animator);
        }
        return copy;
    }

    @Override
    public void inflate(Resources resources, XmlPullParser parser, AttributeSet attributes, Resources.Theme theme)
            throws XmlPullParserException, IOException {
        super.inflate(resources, parser, attributes, theme);
        TypedArray values = resources.obtain(theme, attributes, new int[] {android.R.attr.drawable});
        setDrawable(values.getDrawable(0));
        values.recycle();
        int depth = parser.getDepth();
        while (nextInside(parser, depth)) {
            if (!parser.getName().equals("target")) {
                continue;
            }
            values = resources.obtain(theme, attributes, new int[] {android.R.attr.name,
                android.R.attr.animation});
            String name = values.getString(0);
            int id = values.getResourceId(1, 0);
            values.recycle();
            if (id != 0) {
                Animator animator = AnimatorInflater.loadAnimator(resources, theme, id);
                aim(animator, name);
                animators.add(animator);
                targets.add(name);
            }
        }
    }

    /** Lets an animator change the part with a name. */
    private void aim(Animator animator, String name) {
        if (animator instanceof AnimatorSet) {
            for (Animator child : ((AnimatorSet) animator).getChildAnimations()) {
                aim(child, name);
            }
        } else if (animator instanceof ObjectAnimator) {
            Drawable inner = getDrawable();
            animator.setTarget(inner instanceof VectorDrawable ? ((VectorDrawable) inner).part(name) : inner);
            ((ObjectAnimator) animator).addUpdateListener((ValueAnimator each) -> invalidateSelf());
        }
    }

    @Override
    public void start() {
        if (isRunning() || animators.isEmpty()) {
            return;
        }
        running = new AnimatorSet();
        running.playTogether(animators);
        running.addListener(new AnimatorListenerAdapter() {
            @Override
            public void onAnimationStart(Animator animation) {
                for (AnimationCallback callback : new ArrayList<>(callbacks)) {
                    callback.onAnimationStart(AnimatedVectorDrawable.this);
                }
            }

            @Override
            public void onAnimationEnd(Animator animation) {
                running = null;
                for (AnimationCallback callback : new ArrayList<>(callbacks)) {
                    callback.onAnimationEnd(AnimatedVectorDrawable.this);
                }
            }
        });
        running.start();
    }

    @Override
    public void stop() {
        if (running != null) {
            running.end();
        }
    }

    public void reset() {
        stop();
    }

    @Override
    public boolean isRunning() {
        return running != null;
    }

    @Override
    public void registerAnimationCallback(AnimationCallback callback) {
        callbacks.add(callback);
    }

    @Override
    public boolean unregisterAnimationCallback(AnimationCallback callback) {
        return callbacks.remove(callback);
    }

    @Override
    public void clearAnimationCallbacks() {
        callbacks.clear();
    }
}
