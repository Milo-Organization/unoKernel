package android.view.animation;

import android.graphics.Matrix;

public class Transformation {
    public static final int TYPE_IDENTITY = 0;
    public static final int TYPE_ALPHA = 1;
    public static final int TYPE_MATRIX = 2;
    public static final int TYPE_BOTH = 3;
    protected Matrix mMatrix = new Matrix();
    protected float mAlpha = 1;
    protected int mTransformationType = TYPE_BOTH;

    public void clear() {
        mMatrix.reset();
        mAlpha = 1;
        mTransformationType = TYPE_BOTH;
    }

    public int getTransformationType() {
        return mTransformationType;
    }

    public void setTransformationType(int type) {
        mTransformationType = type;
    }

    public void set(Transformation other) {
        mAlpha = other.mAlpha;
        mMatrix.set(other.mMatrix);
        mTransformationType = other.mTransformationType;
    }

    public void compose(Transformation other) {
        mAlpha *= other.mAlpha;
        mMatrix.preConcat(other.mMatrix);
    }

    public Matrix getMatrix() {
        return mMatrix;
    }

    public void setAlpha(float alpha) {
        mAlpha = alpha;
    }

    public float getAlpha() {
        return mAlpha;
    }
}
