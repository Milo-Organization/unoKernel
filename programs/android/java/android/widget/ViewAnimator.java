package android.widget;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewGroup;
import android.view.animation.Animation;
import android.view.animation.AnimationUtils;

/** Shows one of its views and can change to another one with an animation. */
public class ViewAnimator extends FrameLayout {
    int shown;
    private boolean isFirst = true;
    private boolean animatesFirst = true;
    private Animation in;
    private Animation out;

    public ViewAnimator(Context context) {
        this(context, null);
    }

    public ViewAnimator(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.inAnimation,
            android.R.attr.outAnimation, android.R.attr.animateFirstView});
        if (values.getResourceId(0, 0) != 0) {
            setInAnimation(context, values.getResourceId(0, 0));
        }
        if (values.getResourceId(1, 0) != 0) {
            setOutAnimation(context, values.getResourceId(1, 0));
        }
        animatesFirst = values.getBoolean(2, true);
        values.recycle();
        setMeasureAllChildren(true);
    }

    public void setDisplayedChild(int index) {
        int count = getChildCount();
        shown = index >= count ? 0 : index < 0 ? count - 1 : index;
        boolean hadFocus = getFocusedChild() != null;
        show(!isFirst || animatesFirst);
        if (hadFocus) {
            requestFocus(FOCUS_FORWARD);
        }
    }

    public int getDisplayedChild() {
        return shown;
    }

    public void showNext() {
        setDisplayedChild(shown + 1);
    }

    public void showPrevious() {
        setDisplayedChild(shown - 1);
    }

    private void show(boolean isAnimated) {
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (i == shown) {
                if (isAnimated && in != null) {
                    child.startAnimation(in);
                }
                child.setVisibility(VISIBLE);
                isFirst = false;
            } else {
                if (isAnimated && out != null && child.getVisibility() == VISIBLE) {
                    child.startAnimation(out);
                } else if (child.getAnimation() == in) {
                    child.clearAnimation();
                }
                child.setVisibility(GONE);
            }
        }
    }

    @Override
    public void addView(View child, int index, ViewGroup.LayoutParams params) {
        super.addView(child, index, params);
        child.setVisibility(getChildCount() == 1 ? VISIBLE : GONE);
        if (index >= 0 && shown >= index) {
            setDisplayedChild(shown + 1);
        }
    }

    @Override
    public void removeAllViews() {
        super.removeAllViews();
        shown = 0;
        isFirst = true;
    }

    @Override
    public void removeView(View view) {
        int index = indexOfChild(view);
        if (index >= 0) {
            removeViewAt(index);
        }
    }

    @Override
    public void removeViewAt(int index) {
        super.removeViewAt(index);
        if (getChildCount() == 0) {
            shown = 0;
            isFirst = true;
        } else if (shown >= getChildCount()) {
            setDisplayedChild(getChildCount() - 1);
        } else if (shown == index) {
            setDisplayedChild(shown);
        }
    }

    public View getCurrentView() {
        return getChildAt(shown);
    }

    public Animation getInAnimation() {
        return in;
    }

    public void setInAnimation(Animation animation) {
        in = animation;
    }

    public void setInAnimation(Context context, int id) {
        setInAnimation(AnimationUtils.loadAnimation(context, id));
    }

    public Animation getOutAnimation() {
        return out;
    }

    public void setOutAnimation(Animation animation) {
        out = animation;
    }

    public void setOutAnimation(Context context, int id) {
        setOutAnimation(AnimationUtils.loadAnimation(context, id));
    }

    public boolean getAnimateFirstView() {
        return animatesFirst;
    }

    public void setAnimateFirstView(boolean isOn) {
        animatesFirst = isOn;
    }

    @Override
    public int getBaseline() {
        return getCurrentView() != null ? getCurrentView().getBaseline() : super.getBaseline();
    }
}
