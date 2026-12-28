package android.view.accessibility;

import java.util.ArrayList;
import java.util.List;

/** Nothing here reads the screen aloud yet, so it is always off. */
public final class AccessibilityManager {
    public static final int FLAG_CONTENT_CONTROLS = 4;
    public static final int FLAG_CONTENT_ICONS = 1;
    public static final int FLAG_CONTENT_TEXT = 2;

    public interface AccessibilityStateChangeListener {
        void onAccessibilityStateChanged(boolean isOn);
    }

    public interface TouchExplorationStateChangeListener {
        void onTouchExplorationStateChanged(boolean isOn);
    }

    public boolean isEnabled() {
        return false;
    }

    public boolean isTouchExplorationEnabled() {
        return false;
    }

    public void sendAccessibilityEvent(AccessibilityEvent event) {
    }

    public void interrupt() {
    }

    public List<android.accessibilityservice.AccessibilityServiceInfo> getEnabledAccessibilityServiceList(
            int kinds) {
        return new ArrayList<>();
    }

    public List<android.accessibilityservice.AccessibilityServiceInfo> getInstalledAccessibilityServiceList() {
        return new ArrayList<>();
    }

    public boolean addAccessibilityStateChangeListener(AccessibilityStateChangeListener listener) {
        return true;
    }

    public boolean removeAccessibilityStateChangeListener(AccessibilityStateChangeListener listener) {
        return true;
    }

    public boolean addTouchExplorationStateChangeListener(TouchExplorationStateChangeListener listener) {
        return true;
    }

    public boolean removeTouchExplorationStateChangeListener(TouchExplorationStateChangeListener listener) {
        return true;
    }

    public int getRecommendedTimeoutMillis(int time, int flags) {
        return time;
    }
}
