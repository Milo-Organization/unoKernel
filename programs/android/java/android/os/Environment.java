package android.os;

import java.io.File;

public class Environment {
    public static final String MEDIA_MOUNTED = "mounted";
    public static final String MEDIA_REMOVED = "removed";
    public static final String MEDIA_MOUNTED_READ_ONLY = "mounted_ro";
    public static String DIRECTORY_MUSIC = "Music";
    public static String DIRECTORY_PICTURES = "Pictures";
    public static String DIRECTORY_MOVIES = "Movies";
    public static String DIRECTORY_DOWNLOADS = "Downloads";
    public static String DIRECTORY_DCIM = "Pictures";
    public static String DIRECTORY_DOCUMENTS = "Documents";
    public static String DIRECTORY_ALARMS = "Alarms";
    public static String DIRECTORY_NOTIFICATIONS = "Notifications";
    public static String DIRECTORY_RINGTONES = "Ringtones";
    public static String DIRECTORY_PODCASTS = "Podcasts";

    public static File getExternalStorageDirectory() {
        return new File(System.getProperty("user.home"));
    }

    public static File getExternalStoragePublicDirectory(String kind) {
        return new File(getExternalStorageDirectory(), kind);
    }

    public static String getExternalStorageState() {
        return MEDIA_MOUNTED;
    }

    public static String getExternalStorageState(File path) {
        return MEDIA_MOUNTED;
    }

    public static boolean isExternalStorageEmulated() {
        return true;
    }

    public static boolean isExternalStorageRemovable() {
        return false;
    }

    public static boolean isExternalStorageManager() {
        return true;
    }

    public static File getDataDirectory() {
        return new File(System.getProperty("user.home"));
    }

    public static File getRootDirectory() {
        return new File("/");
    }
}
