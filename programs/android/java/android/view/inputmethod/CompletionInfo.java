package android.view.inputmethod;

public final class CompletionInfo {
    private final long id;
    private final int position;
    private final CharSequence text;

    public CompletionInfo(long id, int position, CharSequence text) {
        this.id = id;
        this.position = position;
        this.text = text;
    }

    public long getId() {
        return id;
    }

    public int getPosition() {
        return position;
    }

    public CharSequence getText() {
        return text;
    }

    public CharSequence getLabel() {
        return null;
    }
}
