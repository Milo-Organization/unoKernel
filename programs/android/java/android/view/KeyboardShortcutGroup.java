package android.view;

public final class KeyboardShortcutGroup {
    private final CharSequence label;

    public KeyboardShortcutGroup(CharSequence label) {
        this.label = label;
    }

    public CharSequence getLabel() {
        return label;
    }
}
