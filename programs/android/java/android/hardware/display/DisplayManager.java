package android.hardware.display;

import android.os.Handler;
import android.view.Display;

public final class DisplayManager {
    public static final String DISPLAY_CATEGORY_BUILT_IN_DISPLAYS = "android.hardware.display.category.BUILT_IN_DISPLAYS";
    public static final String DISPLAY_CATEGORY_PRESENTATION = "android.hardware.display.category.PRESENTATION";

    public interface DisplayListener {
        void onDisplayAdded(int id);

        void onDisplayRemoved(int id);

        void onDisplayChanged(int id);
    }

    public Display getDisplay(int id) {
        return id == 0 ? new Display() : null;
    }

    public Display[] getDisplays() {
        return new Display[] {new Display()};
    }

    public Display[] getDisplays(String category) {
        return category == null ? getDisplays() : new Display[0];
    }

    public void registerDisplayListener(DisplayListener listener, Handler handler) {
    }

    public void unregisterDisplayListener(DisplayListener listener) {
    }
}
