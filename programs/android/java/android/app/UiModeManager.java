package android.app;

import android.content.res.Configuration;
import android.content.res.Resources;

public class UiModeManager {
    public static final int MODE_NIGHT_AUTO = 0;
    public static final int MODE_NIGHT_CUSTOM = 3;
    public static final int MODE_NIGHT_NO = 1;
    public static final int MODE_NIGHT_YES = 2;

    public int getCurrentModeType() {
        return Configuration.UI_MODE_TYPE_NORMAL;
    }

    public void setNightMode(int mode) {
    }

    public void setApplicationNightMode(int mode) {
    }

    public int getNightMode() {
        int now = Resources.getSystem().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return now == Configuration.UI_MODE_NIGHT_YES ? MODE_NIGHT_YES : MODE_NIGHT_NO;
    }

    public float getContrast() {
        return 0;
    }
}
