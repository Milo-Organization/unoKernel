package android.content;

import java.util.ArrayList;
import java.util.List;

public class ClipboardManager extends android.text.ClipboardManager {
    public interface OnPrimaryClipChangedListener {
        void onPrimaryClipChanged();
    }

    private static ClipData own;
    private static String ownText;
    private final List<OnPrimaryClipChangedListener> listeners = new ArrayList<>();

    public void setPrimaryClip(ClipData clip) {
        own = clip;
        ownText = clip.getItemAt(0).coerceToText(null).toString();
        uno.Screen.copy(ownText);
        for (OnPrimaryClipChangedListener listener : new ArrayList<>(listeners)) {
            listener.onPrimaryClipChanged();
        }
    }

    public void clearPrimaryClip() {
        setPrimaryClip(ClipData.newPlainText(null, ""));
    }

    /** What was copied last, in this app or in another program. */
    public ClipData getPrimaryClip() {
        String text = uno.Stage.copied();
        if (own != null && (text == null || text.equals(ownText))) {
            return own;
        }
        return text == null || text.isEmpty() ? null : ClipData.newPlainText(null, text);
    }

    public ClipDescription getPrimaryClipDescription() {
        ClipData clip = getPrimaryClip();
        return clip == null ? null : clip.getDescription();
    }

    public boolean hasPrimaryClip() {
        return getPrimaryClip() != null;
    }

    public void addPrimaryClipChangedListener(OnPrimaryClipChangedListener listener) {
        listeners.add(listener);
    }

    public void removePrimaryClipChangedListener(OnPrimaryClipChangedListener listener) {
        listeners.remove(listener);
    }

    @Override
    public CharSequence getText() {
        ClipData clip = getPrimaryClip();
        return clip == null ? null : clip.getItemAt(0).coerceToText(null);
    }

    @Override
    public void setText(CharSequence text) {
        setPrimaryClip(ClipData.newPlainText(null, text));
    }

    @Override
    public boolean hasText() {
        CharSequence text = getText();
        return text != null && text.length() > 0;
    }
}
