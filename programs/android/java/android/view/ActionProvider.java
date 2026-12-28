package android.view;

import android.content.Context;

public abstract class ActionProvider {
    public interface VisibilityListener {
        void onActionProviderVisibilityChanged(boolean isVisible);
    }

    private VisibilityListener listener;

    public ActionProvider(Context context) {
    }

    public abstract View onCreateActionView();

    public View onCreateActionView(MenuItem item) {
        return onCreateActionView();
    }

    public boolean overridesItemVisibility() {
        return false;
    }

    public boolean isVisible() {
        return true;
    }

    public void refreshVisibility() {
        if (listener != null && overridesItemVisibility()) {
            listener.onActionProviderVisibilityChanged(isVisible());
        }
    }

    public boolean onPerformDefaultAction() {
        return false;
    }

    public boolean hasSubMenu() {
        return false;
    }

    public void onPrepareSubMenu(SubMenu menu) {
    }

    public void setVisibilityListener(VisibilityListener listener) {
        this.listener = listener;
    }
}
