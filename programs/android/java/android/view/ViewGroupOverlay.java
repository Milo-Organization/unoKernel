package android.view;

public class ViewGroupOverlay extends ViewOverlay {
    ViewGroupOverlay(View owner) {
        super(owner);
    }

    public void add(View view) {
        if (view.getParent() instanceof ViewGroup) {
            ((ViewGroup) view.getParent()).removeView(view);
        }
        if (!views.contains(view)) {
            views.add(view);
            owner.invalidate();
        }
    }

    public void remove(View view) {
        views.remove(view);
        owner.invalidate();
    }
}
