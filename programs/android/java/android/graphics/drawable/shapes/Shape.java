package android.graphics.drawable.shapes;

import android.graphics.Canvas;
import android.graphics.Outline;
import android.graphics.Paint;

public abstract class Shape implements Cloneable {
    private float width;
    private float height;

    public final float getWidth() {
        return width;
    }

    public final float getHeight() {
        return height;
    }

    public abstract void draw(Canvas canvas, Paint paint);

    public final void resize(float width, float height) {
        this.width = Math.max(0, width);
        this.height = Math.max(0, height);
        onResize(this.width, this.height);
    }

    public boolean hasAlpha() {
        return true;
    }

    protected void onResize(float width, float height) {
    }

    public void getOutline(Outline outline) {
    }

    @Override
    public Shape clone() throws CloneNotSupportedException {
        return (Shape) super.clone();
    }
}
