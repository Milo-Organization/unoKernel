package android.view.autofill;

import android.graphics.Rect;
import android.view.View;

/** There is nothing that fills in forms, so an app hears that it is off. */
public final class AutofillManager {
    public abstract static class AutofillCallback {
        public static final int EVENT_INPUT_SHOWN = 1;
        public static final int EVENT_INPUT_HIDDEN = 2;
        public static final int EVENT_INPUT_UNAVAILABLE = 3;

        public void onAutofillEvent(View view, int event) {
        }

        public void onAutofillEvent(View view, int id, int event) {
        }
    }

    public boolean isEnabled() {
        return false;
    }

    public boolean isAutofillSupported() {
        return false;
    }

    public boolean hasEnabledAutofillServices() {
        return false;
    }

    public void requestAutofill(View view) {
    }

    public void requestAutofill(View view, int id, Rect area) {
    }

    public void notifyViewEntered(View view) {
    }

    public void notifyViewEntered(View view, int id, Rect area) {
    }

    public void notifyViewExited(View view) {
    }

    public void notifyViewExited(View view, int id) {
    }

    public void notifyViewVisibilityChanged(View view, boolean isVisible) {
    }

    public void notifyViewVisibilityChanged(View view, int id, boolean isVisible) {
    }

    public void notifyValueChanged(View view) {
    }

    public void notifyValueChanged(View view, int id, AutofillValue value) {
    }

    public void notifyViewClicked(View view) {
    }

    public void notifyViewClicked(View view, int id) {
    }

    public void commit() {
    }

    public void cancel() {
    }

    public void disableAutofillServices() {
    }

    public void registerCallback(AutofillCallback callback) {
    }

    public void unregisterCallback(AutofillCallback callback) {
    }
}
