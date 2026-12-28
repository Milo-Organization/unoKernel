package android.content.pm;

import android.graphics.drawable.Drawable;
import android.os.Bundle;

public class PackageItemInfo {
    public String name;
    public String packageName;
    public int labelRes;
    public CharSequence nonLocalizedLabel;
    public int icon;
    public int banner;
    public int logo;
    public Bundle metaData;

    public CharSequence loadLabel(PackageManager manager) {
        return nonLocalizedLabel != null ? nonLocalizedLabel : labelRes != 0 ? manager.getText(packageName, labelRes,
                null) : name != null ? name : packageName;
    }

    public Drawable loadIcon(PackageManager manager) {
        return icon == 0 ? manager.getDefaultActivityIcon() : manager.getDrawable(packageName, icon, null);
    }

    public Drawable loadUnbadgedIcon(PackageManager manager) {
        return loadIcon(manager);
    }
}
