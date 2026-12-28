package android.view;

import android.graphics.Point;
import android.graphics.Rect;
import android.util.DisplayMetrics;

/** To an app its window is the whole screen. */
public final class Display {
    public static final int DEFAULT_DISPLAY = 0;
    public static final int FLAG_PRESENTATION = 8;
    public static final int FLAG_PRIVATE = 4;
    public static final int FLAG_ROUND = 16;
    public static final int FLAG_SECURE = 2;
    public static final int FLAG_SUPPORTS_PROTECTED_BUFFERS = 1;
    public static final int INVALID_DISPLAY = -1;
    public static final int STATE_DOZE = 3;
    public static final int STATE_DOZE_SUSPEND = 4;
    public static final int STATE_OFF = 1;
    public static final int STATE_ON = 2;
    public static final int STATE_ON_SUSPEND = 6;
    public static final int STATE_UNKNOWN = 0;
    public static final int STATE_VR = 5;

    public static final class Mode {
        public int getModeId() {
            return 1;
        }

        public int getPhysicalWidth() {
            return uno.Stage.get().width();
        }

        public int getPhysicalHeight() {
            return uno.Stage.get().height();
        }

        public float getRefreshRate() {
            return 60;
        }
    }

    public int getDisplayId() {
        return DEFAULT_DISPLAY;
    }

    public boolean isValid() {
        return true;
    }

    public int getFlags() {
        return 0;
    }

    public String getName() {
        return "Screen";
    }

    public int getState() {
        return STATE_ON;
    }

    public int getRotation() {
        return Surface.ROTATION_0;
    }

    public float getRefreshRate() {
        return 60;
    }

    public Mode getMode() {
        return new Mode();
    }

    public Mode[] getSupportedModes() {
        return new Mode[] {new Mode()};
    }

    public boolean isHdr() {
        return false;
    }

    public boolean isWideColorGamut() {
        return false;
    }

    public int getWidth() {
        return uno.Stage.get().width();
    }

    public int getHeight() {
        return uno.Stage.get().height();
    }

    public void getSize(Point size) {
        size.set(getWidth(), getHeight());
    }

    public void getRealSize(Point size) {
        getSize(size);
    }

    public void getRectSize(Rect size) {
        size.set(0, 0, getWidth(), getHeight());
    }

    public void getMetrics(DisplayMetrics metrics) {
        metrics.setTo(android.content.res.Resources.getSystem().getDisplayMetrics());
    }

    public void getRealMetrics(DisplayMetrics metrics) {
        getMetrics(metrics);
    }

    public DisplayCutout getCutout() {
        return null;
    }
}
