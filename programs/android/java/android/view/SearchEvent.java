package android.view;

public class SearchEvent {
    private final InputDevice device;

    public SearchEvent(InputDevice device) {
        this.device = device;
    }

    public InputDevice getInputDevice() {
        return device;
    }
}
