package android.view;

import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import java.util.ArrayList;
import java.util.List;

/** Drawings on top of a view. */
public class ViewOverlay {
    final View owner;
    final List<Drawable> drawables = new ArrayList<>();
    final List<View> views = new ArrayList<>();

    ViewOverlay(View owner) {
        this.owner = owner;
    }

    public void add(Drawable drawable) {
        if (!drawables.contains(drawable)) {
            drawables.add(drawable);
            drawable.setCallback(owner);
            owner.invalidate();
        }
    }

    public void remove(Drawable drawable) {
        if (drawables.remove(drawable)) {
            drawable.setCallback(null);
            owner.invalidate();
        }
    }

    public void clear() {
        drawables.clear();
        views.clear();
        owner.invalidate();
    }

    void draw(Canvas canvas) {
        for (Drawable drawable : new ArrayList<>(drawables)) {
            drawable.draw(canvas);
        }
        for (View view : new ArrayList<>(views)) {
            view.drawInParent(canvas, owner);
        }
    }
}
