package android.content.pm;

public class ResolveInfo {
    public ActivityInfo activityInfo;
    public ServiceInfo serviceInfo;
    public ProviderInfo providerInfo;
    public android.content.IntentFilter filter;
    public int priority;
    public int preferredOrder;
    public int match;
    public boolean isDefault;
    public int labelRes;
    public CharSequence nonLocalizedLabel;
    public int icon;
    public String resolvePackageName;

    private ComponentInfo info() {
        return activityInfo != null ? activityInfo : serviceInfo != null ? serviceInfo : providerInfo;
    }

    public CharSequence loadLabel(PackageManager manager) {
        return info().loadLabel(manager);
    }

    public android.graphics.drawable.Drawable loadIcon(PackageManager manager) {
        return info().loadIcon(manager);
    }

    public final int getIconResource() {
        return info().getIconResource();
    }
}
