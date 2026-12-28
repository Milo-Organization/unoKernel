package android.view.animation;

import android.content.Context;
import android.content.res.TypedArray;
import android.util.AttributeSet;

public class RotateAnimation extends Animation {
    private final float from;
    private final float to;
    private final Description pivotX;
    private final Description pivotY;
    private float x;
    private float y;

    public RotateAnimation(Context context, AttributeSet attributes) {
        super(context, attributes);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.fromDegrees,
            android.R.attr.toDegrees, android.R.attr.pivotX, android.R.attr.pivotY});
        from = values.getFloat(0, 0);
        to = values.getFloat(1, 0);
        pivotX = Description.of(values.peekValue(2));
        pivotY = Description.of(values.peekValue(3));
        values.recycle();
    }

    public RotateAnimation(float from, float to) {
        this(from, to, ABSOLUTE, 0, ABSOLUTE, 0);
    }

    public RotateAnimation(float from, float to, float pivotX, float pivotY) {
        this(from, to, ABSOLUTE, pivotX, ABSOLUTE, pivotY);
    }

    public RotateAnimation(float from, float to, int typeX, float pivotX, int typeY, float pivotY) {
        this.from = from;
        this.to = to;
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
        result.getMatrix().setRotate(from + (to - from) * share, x, y);
    }
}
