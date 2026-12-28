package uno;

import android.content.Context;
import android.content.Intent;
import android.widget.Toast;

/** What an app asks other apps for. */
final class Outside {
    private Outside() {
    }

    /** Starts a program of the desktop with a link or a file. */
    static native boolean start(String program, String argument);

    /** Whether someone else can do it. */
    static boolean open(Context context, Intent intent) {
        String action = intent.getAction() == null ? "" : intent.getAction();
        String scheme = intent.getScheme() == null ? "" : intent.getScheme();
        if (action.equals(Intent.ACTION_CHOOSER)) {
            Intent inner = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            return inner != null && open(context, inner);
        }
        if (action.equals(Intent.ACTION_VIEW) && (scheme.equals("http") || scheme.equals("https"))) {
            return start("web", intent.getDataString());
        }
        if (action.equals(Intent.ACTION_SEND) && intent.getStringExtra(Intent.EXTRA_TEXT) != null) {
            // There is no app to share with, but the text can go anywhere from the clipboard.
            Screen.copy(intent.getStringExtra(Intent.EXTRA_TEXT));
            Toast.makeText(context, "Copied. You can paste it anywhere.", Toast.LENGTH_SHORT).show();
            return true;
        }
        return false;
    }
}
