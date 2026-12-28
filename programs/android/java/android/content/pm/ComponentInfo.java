package android.content.pm;

public class ComponentInfo extends PackageItemInfo {
    public ApplicationInfo applicationInfo;
    public String processName;
    public int descriptionRes;
    public boolean enabled = true;
    public boolean exported;
    public boolean directBootAware;

    @Override
    public CharSequence loadLabel(PackageManager manager) {
        return labelRes == 0 && nonLocalizedLabel == null ? applicationInfo.loadLabel(manager) : super.loadLabel(
                manager);
    }

    public boolean isEnabled() {
        return enabled;
    }

    public final int getIconResource() {
        return icon != 0 ? icon : applicationInfo.icon;
    }

    @Override
    public android.graphics.drawable.Drawable loadIcon(PackageManager manager) {
        return icon == 0 ? applicationInfo.loadIcon(manager) : super.loadIcon(manager);
    }
}
