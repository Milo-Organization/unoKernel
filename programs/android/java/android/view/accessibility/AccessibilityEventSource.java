package android.view.accessibility;

public interface AccessibilityEventSource {
    void sendAccessibilityEvent(int type);

    void sendAccessibilityEventUnchecked(AccessibilityEvent event);
}
