package android.graphics.drawable;

import android.graphics.drawable.shapes.RoundRectShape;
import java.util.Arrays;

public class PaintDrawable extends ShapeDrawable {
    public PaintDrawable() {
    }

    public PaintDrawable(int color) {
        getPaint().setColor(color);
    }

    public void setCornerRadius(float radius) {
        float[] radii = new float[8];
        Arrays.fill(radii, radius);
        setCornerRadii(radii);
    }

    public void setCornerRadii(float[] radii) {
        setShape(radii == null ? null : new RoundRectShape(radii, null, null));
    }
}
