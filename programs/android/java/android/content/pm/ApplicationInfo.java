package android.content.pm;

public class ApplicationInfo extends PackageItemInfo {
    public static final int FLAG_SYSTEM = 1;
    public static final int FLAG_DEBUGGABLE = 2;
    public static final int FLAG_HAS_CODE = 4;
    public static final int FLAG_UPDATED_SYSTEM_APP = 0x80;
    public static final int FLAG_SUPPORTS_RTL = 0x400000;
    public static final int FLAG_INSTALLED = 0x800000;
    public static final int FLAG_LARGE_HEAP = 0x100000;

    public String className;
    public String processName;
    public String taskAffinity;
    public String permission;
    public int theme;
    public int flags;
    public String sourceDir;
    public String publicSourceDir;
    public String[] splitSourceDirs;
    public String dataDir;
    public String deviceProtectedDataDir;
    public String nativeLibraryDir;
    public int uid = 10000;
    public int minSdkVersion = 1;
    public int targetSdkVersion = 1;
    public boolean enabled = true;
    public int category = -1;
}
