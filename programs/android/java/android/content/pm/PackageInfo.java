package android.content.pm;

public class PackageInfo {
    public String packageName;
    public int versionCode;
    public String versionName;
    public String sharedUserId;
    public ApplicationInfo applicationInfo;
    public long firstInstallTime;
    public long lastUpdateTime;
    public ActivityInfo[] activities;
    public ActivityInfo[] receivers;
    public ServiceInfo[] services;
    public ProviderInfo[] providers;
    public String[] requestedPermissions;
    public int[] requestedPermissionsFlags;
    public Signature[] signatures;
    public FeatureInfo[] reqFeatures;
    public int installLocation = -1;

    public long getLongVersionCode() {
        return versionCode;
    }

    public void setLongVersionCode(long code) {
        versionCode = (int) code;
    }
}
