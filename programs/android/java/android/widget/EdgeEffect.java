package android.widget;

import android.content.Context;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.util.AttributeSet;

/** On phones the end of a list glows or stretches. Here nothing happens there. */
public class EdgeEffect {
    public static final BlendMode DEFAULT_BLEND_MODE = BlendMode.SRC_ATOP;
    private int color;

    public EdgeEffect(Context context) {
    }

    public EdgeEffect(Context context, AttributeSet attributes) {
    }

    public void setSize(int width, int height) {
    }

    public boolean isFinished() {
        return true;
    }

    public void finish() {
    }

    public void onPull(float distance) {
    }

    public void onPull(float distance, float place) {
    }

    public float onPullDistance(float distance, float place) {
        return 0;
    }

    public float getDistance() {
        return 0;
    }

    public void onRelease() {
    }

    public void onAbsorb(int speed) {
    }

    public void setColor(int color) {
        this.color = color;
    }

    public int getColor() {
        return color;
    }

    public void setBlendMode(BlendMode mode) {
    }

    public BlendMode getBlendMode() {
        return DEFAULT_BLEND_MODE;
    }

    public boolean draw(Canvas canvas) {
        return false;
    }

    public int getMaxHeight() {
        return 0;
    }
}
