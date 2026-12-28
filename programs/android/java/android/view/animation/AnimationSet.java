package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;
import java.util.ArrayList;
import java.util.List;

public class AnimationSet extends Animation {
    private List<Animation> parts = new ArrayList<>();
    private final boolean sharesInterpolator;
    private boolean hasDuration;

    public AnimationSet(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {
            android.R.attr.shareInterpolator, android.R.attr.duration});
        sharesInterpolator = values.getBoolean(0, true);
        hasDuration = values.hasValue(1);
        values.recycle();
    }

    public AnimationSet(boolean sharesInterpolator) {
        this.sharesInterpolator = sharesInterpolator;
    }

    public void addAnimation(Animation animation) {
        parts.add(animation);
    }

    public List<Animation> getAnimations() {
        return parts;
    }

    @Override
    public void setDuration(long duration) {
        super.setDuration(duration);
        hasDuration = true;
    }

    @Override
    public long getDuration() {
        if (hasDuration) {
            return super.getDuration();
        }
        long most = 0;
        for (Animation part : parts) {
            most = Math.max(most, part.getStartOffset() + part.getDuration());
        }
        return most;
    }

    @Override
    public void setStartTime(long time) {
        super.setStartTime(time);
        for (Animation part : parts) {
            part.setStartTime(time);
        }
    }

    @Override
    public void reset() {
        super.reset();
        if (parts != null) {
            for (Animation part : parts) {
                part.reset();
            }
        }
    }

    @Override
    public void initialize(int width, int height, int parentWidth, int parentHeight) {
        super.initialize(width, height, parentWidth, parentHeight);
        for (Animation part : parts) {
            if (hasDuration) {
                part.setDuration(super.getDuration());
            }
            if (getFillAfter()) {
                part.setFillAfter(true);
            }
            if (sharesInterpolator) {
                part.setInterpolator(getInterpolator());
            }
            part.initialize(width, height, parentWidth, parentHeight);
        }
    }

    private AnimationListener listener;

    @Override
    public void setAnimationListener(AnimationListener listener) {
        this.listener = listener;
    }

    @Override
    public boolean getTransformation(long now, Transformation result) {
        if (getStartTime() == START_ON_FIRST_FRAME) {
            super.setStartTime(now);
        }
        long own = now - getStartOffset();
        boolean hasMore = false;
        if (!mStarted) {
            mStarted = true;
            if (listener != null) {
                listener.onAnimationStart(this);
            }
        }
        result.clear();
        Transformation each = new Transformation();
        for (int i = parts.size() - 1; i >= 0; i--) {
            each.clear();
            hasMore |= parts.get(i).getTransformation(own, each);
            result.compose(each);
        }
        if (!hasMore && !mEnded) {
            mEnded = true;
            if (listener != null) {
                listener.onAnimationEnd(this);
            }
        }
        return hasMore;
    }

    @Override
    public void cancel() {
        for (Animation part : parts) {
            part.cancel();
        }
        if (mStarted && !mEnded) {
            mEnded = true;
            if (listener != null) {
                listener.onAnimationEnd(this);
            }
        }
    }
}
