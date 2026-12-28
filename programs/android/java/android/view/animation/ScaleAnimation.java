package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

public class ScaleAnimation extends Animation {
    private final float fromX;
    private final float toX;
    private final float fromY;
    private final float toY;
    private final Description pivotX;
    private final Description pivotY;
    private float x;
    private float y;

    public ScaleAnimation(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fromXScale,
            android.R.attr.toXScale, android.R.attr.fromYScale, android.R.attr.toYScale, android.R.attr.pivotX,
            android.R.attr.pivotY});
        fromX = scale(values, 0);
        toX = scale(values, 1);
        fromY = scale(values, 2);
        toY = scale(values, 3);
        pivotX = Description.of(values.peekValue(4));
        pivotY = Description.of(values.peekValue(5));
        values.recycle();
    }

    private static float scale(TypedArray values, int index) {
        return values.getType(index) == android.util.TypedValue.TYPE_FRACTION ? values.getFraction(index, 1, 1, 1)
                : values.getFloat(index, 1);
    }

    public ScaleAnimation(float fromX, float toX, float fromY, float toY) {
        this(fromX, toX, fromY, toY, ABSOLUTE, 0, ABSOLUTE, 0);
    }

    public ScaleAnimation(float fromX, float toX, float fromY, float toY, float pivotX, float pivotY) {
        this(fromX, toX, fromY, toY, ABSOLUTE, pivotX, ABSOLUTE, pivotY);
    }

    public ScaleAnimation(float fromX, float toX, float fromY, float toY, int typeX, float pivotX, int typeY,
            float pivotY) {
        this.fromX = fromX;
        this.toX = toX;
        this.fromY = fromY;
        this.toY = toY;
        this.pivotX = new Description();
        this.pivotX.type = typeX;
        this.pivotX.value = pivotX;
        this.pivotY = new Description();
        this.pivotY.type = typeY;
        this.pivotY.value = pivotY;
    }

    @Override
    public void initialize(int width, int height, int parentWidth, int parentHeight) {
        super.initialize(width, height, parentWidth, parentHeight);
        x = resolveSize(pivotX.type, pivotX.value, width, parentWidth);
        y = resolveSize(pivotY.type, pivotY.value, height, parentHeight);
    }

    @Override
    protected void applyTransformation(float share, Transformation result) {
        result.getMatrix().setScale(fromX + (toX - fromX) * share, fromY + (toY - fromY) * share, x, y);
    }
}
