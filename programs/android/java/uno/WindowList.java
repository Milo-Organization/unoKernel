package uno;

import android.view.Display;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewRoot;
import android.view.WindowManager;

/** Puts views over the others in the window of the app. All belong to one activity, or to none. */
public final class WindowList implements WindowManager {
    private final Object owner;

    public WindowList(Object owner) {
        this.owner = owner;
    }

    @Override
    public Display getDefaultDisplay() {
        return new Display();
    }

    @Override
    public void addView(View view, ViewGroup.LayoutParams params) {
        if (Stage.get().find(view) != null) {
            throw new IllegalStateException("View " + view + " has already been added to the window manager.");
        }
        LayoutParams all = (LayoutParams) params;
        if (all.type == LayoutParams.TYPE_APPLICATION_OVERLAY) {
            throw new BadTokenException("An app cannot draw over other apps.");
        }
        Stage.get().add(owner, view, all);
    }

    private static ViewRoot find(View view) {
        ViewRoot root = Stage.get().find(view);
        if (root == null) {
            throw new IllegalArgumentException("View=" + view + " not attached to window manager");
        }
        return root;
    }

    @Override
    public void updateViewLayout(View view, ViewGroup.LayoutParams params) {
        find(view).change((LayoutParams) params);
    }

    @Override
    public void removeView(View view) {
        Stage.get().remove(find(view));
    }

    @Override
    public void removeViewImmediate(View view) {
        removeView(view);
    }
}
