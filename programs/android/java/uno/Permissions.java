package uno;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;

/** What an app may do. The user is asked for what could be private. */
public final class Permissions {
    /** What to say when an app asks for one of these. All others need no question. */
    private static final Map<String, String> QUESTIONS = new HashMap<>();

    static {
        QUESTIONS.put("READ_EXTERNAL_STORAGE", "read your files");
        QUESTIONS.put("WRITE_EXTERNAL_STORAGE", "change your files");
        QUESTIONS.put("READ_MEDIA_IMAGES", "see your pictures");
        QUESTIONS.put("READ_MEDIA_VIDEO", "see your videos");
        QUESTIONS.put("READ_MEDIA_AUDIO", "hear your music");
        QUESTIONS.put("POST_NOTIFICATIONS", "send you notifications");
        QUESTIONS.put("RECORD_AUDIO", "record sound");
        QUESTIONS.put("CAMERA", "take pictures and videos");
    }

    /** These belong to things that this computer has nothing for. */
    private static final java.util.Set<String> NEVER = new java.util.HashSet<>(Arrays.asList("ACCESS_FINE_LOCATION",
            "ACCESS_COARSE_LOCATION", "ACCESS_BACKGROUND_LOCATION", "READ_CONTACTS", "WRITE_CONTACTS",
            "GET_ACCOUNTS", "READ_CALENDAR", "WRITE_CALENDAR", "READ_PHONE_STATE", "READ_PHONE_NUMBERS",
            "CALL_PHONE", "READ_CALL_LOG", "WRITE_CALL_LOG", "SEND_SMS", "RECEIVE_SMS", "READ_SMS", "BODY_SENSORS",
            "ACTIVITY_RECOGNITION", "BLUETOOTH_CONNECT", "BLUETOOTH_SCAN", "BLUETOOTH_ADVERTISE",
            "NEARBY_WIFI_DEVICES", "SYSTEM_ALERT_WINDOW", "WRITE_SETTINGS", "PACKAGE_USAGE_STATS"));

    private final App app;

    Permissions(App app) {
        this.app = app;
    }

    private static String shortName(String permission) {
        return permission.substring(permission.lastIndexOf('.') + 1);
    }

    private SharedPreferences answers() {
        return app.context().getSharedPreferences("uno.permissions", 0);
    }

    private boolean isDeclared(String permission) {
        String[] all = app.manifest().app.requestedPermissions;
        return all != null && Arrays.asList(all).contains(permission);
    }

    boolean has(String permission) {
        String name = shortName(permission);
        return isDeclared(permission) && !NEVER.contains(name) && (!QUESTIONS.containsKey(name) || answers()
                .getBoolean(permission, false));
    }

    /** Asks the user for everything that is still open, and then tells the activity. */
    public void ask(Activity activity, String[] permissions, int code) {
        askNext(activity, permissions, 0, code);
    }

    private void askNext(Activity activity, String[] permissions, int index, int code) {
        if (index == permissions.length) {
            int[] results = new int[permissions.length];
            for (int i = 0; i < results.length; i++) {
                results[i] = has(permissions[i]) ? PackageManager.PERMISSION_GRANTED
                        : PackageManager.PERMISSION_DENIED;
            }
            app.handler().post(() -> {
                if (!activity.isDestroyed()) {
                    activity.onRequestPermissionsResult(code, permissions, results);
                }
            });
            return;
        }
        String permission = permissions[index];
        String what = QUESTIONS.get(shortName(permission));
        if (what == null || has(permission) || !isDeclared(permission)) {
            askNext(activity, permissions, index + 1, code);
            return;
        }
        CharSequence name = app.packages().getApplicationLabel(app.manifest().app.applicationInfo);
        AlertDialog.Builder question = new AlertDialog.Builder(activity);
        question.setMessage("Allow " + name + " to " + what + "?");
        question.setPositiveButton("Allow", (dialog, which) -> answers().edit().putBoolean(permission, true).apply());
        question.setNegativeButton("Don't allow", null);
        question.setOnDismissListener(dialog -> askNext(activity, permissions, index + 1, code));
        question.show();
    }
}
