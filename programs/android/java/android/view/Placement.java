package android.view;

import android.graphics.Matrix;

/** How a view is moved, turned, stretched and faded after its layout. */
final class Placement {
    float x;
    float y;
    float z;
    float elevation;
    float rotation;
    float rotationX;
    float rotationY;
    float scaleX = 1;
    float scaleY = 1;
    float alpha = 1;
    float extraAlpha = 1;
    float pivotX;
    float pivotY;
    boolean hasPivot;
    private final Matrix matrix = new Matrix();
    private boolean isOld = true;
    private int width;
    private int height;

    void change() {
        isOld = true;
    }

    boolean isPlain() {
        return x == 0 && y == 0 && isStraight();
    }

    /** Whether it is only moved. */
    boolean isStraight() {
        return rotation == 0 && scaleX == 1 && scaleY == 1 && rotationX == 0 && rotationY == 0;
    }

    Matrix matrix(int width, int height) {
        if (isOld || width != this.width || height != this.height) {
            isOld = false;
            this.width = width;
            this.height = height;
            float centerX = hasPivot ? pivotX : width / 2f;
            float centerY = hasPivot ? pivotY : height / 2f;
            // Turning into the depth of the screen looks like getting narrower.
            float narrowX = scaleX * (float) Math.cos(Math.toRadians(rotationY));
            float narrowY = scaleY * (float) Math.cos(Math.toRadians(rotationX));
            matrix.setTranslate(x, y);
            matrix.preRotate(rotation, centerX, centerY);
            matrix.preScale(narrowX, narrowY, centerX, centerY);
        }
        return matrix;
    }
}
