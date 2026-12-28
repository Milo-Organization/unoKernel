package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

public class TranslateAnimation extends Animation {
    /** From x, to x, from y and to y. */
    private final Description[] places = new Description[4];
    private final float[] sizes = new float[4];

    public TranslateAnimation(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fromXDelta,
            android.R.attr.toXDelta, android.R.attr.fromYDelta, android.R.attr.toYDelta});
        for (int i = 0; i < 4; i++) {
            places[i] = Description.of(values.peekValue(i));
        }
        values.recycle();
    }

    public TranslateAnimation(float fromX, float toX, float fromY, float toY) {
        this(ABSOLUTE, fromX, ABSOLUTE, toX, ABSOLUTE, fromY, ABSOLUTE, toY);
    }

    public TranslateAnimation(int fromXType, float fromX, int toXType, float toX, int fromYType, float fromY,
            int toYType, float toY) {
        int[] types = {fromXType, toXType, fromYType, toYType};
        float[] values = {fromX, toX, fromY, toY};
        for (int i = 0; i < 4; i++) {
            places[i] = new Description();
            places[i].type = types[i];
            places[i].value = values[i];
            sizes[i] = values[i];
        }
    }

    @Override
    public void initialize(int width, int height, int parentWidth, int parentHeight) {
        super.initialize(width, height, parentWidth, parentHeight);
        for (int i = 0; i < 4; i++) {
            sizes[i] = resolveSize(places[i].type, places[i].value, i < 2 ? width : height, i < 2 ? parentWidth
                    : parentHeight);
        }
    }

    @Override
    protected void applyTransformation(float share, Transformation result) {
        result.getMatrix().setTranslate(sizes[0] + (sizes[1] - sizes[0]) * share, sizes[2] + (sizes[3] - sizes[2])
                * share);
    }
}
