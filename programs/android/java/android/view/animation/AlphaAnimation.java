package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

public class AlphaAnimation extends Animation {
    private final float from;
    private final float to;

    public AlphaAnimation(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fromAlpha,
            android.R.attr.toAlpha});
        from = values.getFloat(0, 1);
        to = values.getFloat(1, 1);
        values.recycle();
    }

    public AlphaAnimation(float from, float to) {
        this.from = from;
        this.to = to;
    }

    @Override
    protected void applyTransformation(float share, Transformation result) {
        result.setAlpha(from + (to - from) * share);
    }

    @Override
    public boolean willChangeTransformationMatrix() {
        return false;
    }

    @Override
    public boolean willChangeBounds() {
        return false;
    }
}
