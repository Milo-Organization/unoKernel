package android.database;

import android.net.Uri;
import android.os.Handler;

public abstract class ContentObserver {
    private final Handler handler;

    public ContentObserver(Handler handler) {
        this.handler = handler;
    }

    public boolean deliverSelfNotifications() {
        return false;
    }

    public void onChange(boolean isOwn) {
    }

    public void onChange(boolean isOwn, Uri uri) {
        onChange(isOwn);
    }

    public final void dispatchChange(boolean isOwn, Uri uri) {
        if (handler == null) {
            onChange(isOwn, uri);
        } else {
            handler.post(() -> onChange(isOwn, uri));
        }
    }
}
