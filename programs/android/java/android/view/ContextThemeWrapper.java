package android.view;

import android.content.Context;
import android.content.ContextWrapper;
import android.content.res.AssetManager;
import android.content.res.Configuration;
import android.content.res.Resources;

/** A context with another theme. */
public class ContextThemeWrapper extends ContextWrapper {
    private int id;
    private Resources.Theme theme;
    private LayoutInflater inflater;
    private Configuration other;
    private Resources resources;

    public ContextThemeWrapper() {
        super(null);
    }

    public ContextThemeWrapper(Context base, int id) {
        super(base);
        this.id = id;
    }

    public ContextThemeWrapper(Context base, Resources.Theme theme) {
        super(base);
        this.theme = theme;
    }

    @Override
    protected void attachBaseContext(Context base) {
        super.attachBaseContext(base);
    }

    public void applyOverrideConfiguration(Configuration configuration) {
        if (resources != null) {
            throw new IllegalStateException("getResources() or getAssets() has already been called");
        }
        if (other != null) {
            throw new IllegalStateException("Override configuration has already been set");
        }
        other = new Configuration(configuration);
    }

    public Configuration getOverrideConfiguration() {
        return other;
    }

    @Override
    public AssetManager getAssets() {
        return getResources().getAssets();
    }

    @Override
    public Resources getResources() {
        if (resources == null) {
            resources = other == null ? super.getResources() : createConfigurationContext(other).getResources();
        }
        return resources;
    }

    @Override
    public void setTheme(int id) {
        if (this.id != id) {
            this.id = id;
            begin();
        }
    }

    public void setTheme(Resources.Theme theme) {
        this.theme = theme;
    }

    public int getThemeId() {
        return id;
    }

    @Override
    public Resources.Theme getTheme() {
        if (theme == null) {
            id = id == 0 ? android.R.style.Theme_DeviceDefault_Light_DarkActionBar : id;
            begin();
        }
        return theme;
    }

    private void begin() {
        boolean isFirst = theme == null;
        if (isFirst) {
            theme = getResources().newTheme();
            Resources.Theme before = getBaseContext() == null ? null : getBaseContext().getTheme();
            if (before != null) {
                theme.setTo(before);
            }
        }
        onApplyThemeResource(theme, id, isFirst);
    }

    protected void onApplyThemeResource(Resources.Theme theme, int id, boolean isFirst) {
        theme.applyStyle(id, true);
    }

    @Override
    public Object getSystemService(String name) {
        if (LAYOUT_INFLATER_SERVICE.equals(name)) {
            if (inflater == null) {
                inflater = LayoutInflater.from(getBaseContext()).cloneInContext(this);
            }
            return inflater;
        }
        return getBaseContext().getSystemService(name);
    }
}
