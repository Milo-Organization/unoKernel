package android.view.inputmethod;

import android.content.ClipDescription;
import android.net.Uri;

public final class InputContentInfo {
    private final Uri content;
    private final ClipDescription description;
    private final Uri link;

    public InputContentInfo(Uri content, ClipDescription description) {
        this(content, description, null);
    }

    public InputContentInfo(Uri content, ClipDescription description, Uri link) {
        this.content = content;
        this.description = description;
        this.link = link;
    }

    public Uri getContentUri() {
        return content;
    }

    public ClipDescription getDescription() {
        return description;
    }

    public Uri getLinkUri() {
        return link;
    }

    public void requestPermission() {
    }

    public void releasePermission() {
    }
}
