package android.content.res;

import java.util.Locale;

public final class Configuration implements android.os.Parcelable, Comparable<Configuration> {
    public static final int DENSITY_DPI_UNDEFINED = 0;
    public static final int ORIENTATION_UNDEFINED = 0;
    public static final int ORIENTATION_PORTRAIT = 1;
    public static final int ORIENTATION_LANDSCAPE = 2;
    public static final int SCREENLAYOUT_SIZE_MASK = 15;
    public static final int SCREENLAYOUT_SIZE_UNDEFINED = 0;
    public static final int SCREENLAYOUT_SIZE_SMALL = 1;
    public static final int SCREENLAYOUT_SIZE_NORMAL = 2;
    public static final int SCREENLAYOUT_SIZE_LARGE = 3;
    public static final int SCREENLAYOUT_SIZE_XLARGE = 4;
    public static final int SCREENLAYOUT_LAYOUTDIR_LTR = 0x40;
    public static final int SCREENLAYOUT_LONG_NO = 0x10;
    public static final int UI_MODE_NIGHT_MASK = 0x30;
    public static final int UI_MODE_NIGHT_UNDEFINED = 0;
    public static final int UI_MODE_NIGHT_NO = 0x10;
    public static final int UI_MODE_NIGHT_YES = 0x20;
    public static final int UI_MODE_TYPE_MASK = 15;
    public static final int UI_MODE_TYPE_NORMAL = 1;
    public static final int UI_MODE_TYPE_DESK = 2;
    public static final int UI_MODE_TYPE_CAR = 3;
    public static final int UI_MODE_TYPE_TELEVISION = 4;
    public static final int UI_MODE_TYPE_WATCH = 6;
    public static final int KEYBOARD_UNDEFINED = 0;
    public static final int KEYBOARD_NOKEYS = 1;
    public static final int KEYBOARD_QWERTY = 2;
    public static final int KEYBOARDHIDDEN_NO = 1;
    public static final int KEYBOARDHIDDEN_YES = 2;
    public static final int HARDKEYBOARDHIDDEN_NO = 1;
    public static final int HARDKEYBOARDHIDDEN_YES = 2;
    public static final int TOUCHSCREEN_NOTOUCH = 1;
    public static final int TOUCHSCREEN_FINGER = 3;
    public static final int NAVIGATION_NONAV = 1;

    public float fontScale = 1;
    public int mcc;
    public int mnc;
    public Locale locale = Locale.getDefault();
    public int screenLayout = SCREENLAYOUT_SIZE_NORMAL | SCREENLAYOUT_LAYOUTDIR_LTR | SCREENLAYOUT_LONG_NO;
    public int touchscreen = TOUCHSCREEN_FINGER;
    public int keyboard = KEYBOARD_QWERTY;
    public int keyboardHidden = KEYBOARDHIDDEN_NO;
    public int hardKeyboardHidden = HARDKEYBOARDHIDDEN_NO;
    public int navigation = NAVIGATION_NONAV;
    public int navigationHidden;
    public int orientation = ORIENTATION_PORTRAIT;
    public int uiMode = UI_MODE_TYPE_NORMAL | UI_MODE_NIGHT_NO;
    public int screenWidthDp;
    public int screenHeightDp;
    public int smallestScreenWidthDp;
    public int densityDpi = 160;
    public int colorMode;
    public int fontWeightAdjustment;

    public Configuration() {
    }

    public Configuration(Configuration other) {
        setTo(other);
    }

    public void setTo(Configuration other) {
        fontScale = other.fontScale;
        mcc = other.mcc;
        mnc = other.mnc;
        locale = other.locale;
        screenLayout = other.screenLayout;
        touchscreen = other.touchscreen;
        keyboard = other.keyboard;
        keyboardHidden = other.keyboardHidden;
        hardKeyboardHidden = other.hardKeyboardHidden;
        navigation = other.navigation;
        navigationHidden = other.navigationHidden;
        orientation = other.orientation;
        uiMode = other.uiMode;
        screenWidthDp = other.screenWidthDp;
        screenHeightDp = other.screenHeightDp;
        smallestScreenWidthDp = other.smallestScreenWidthDp;
        densityDpi = other.densityDpi;
        colorMode = other.colorMode;
        fontWeightAdjustment = other.fontWeightAdjustment;
    }

    public void setToDefaults() {
        setTo(new Configuration());
    }

    /** What the window says about itself. */
    public void setSize(int width, int height, boolean isDark) {
        screenWidthDp = width;
        screenHeightDp = height;
        smallestScreenWidthDp = Math.min(width, height);
        orientation = width > height ? ORIENTATION_LANDSCAPE : ORIENTATION_PORTRAIT;
        int size = smallestScreenWidthDp >= 720 ? SCREENLAYOUT_SIZE_XLARGE : smallestScreenWidthDp >= 480
                ? SCREENLAYOUT_SIZE_LARGE : SCREENLAYOUT_SIZE_NORMAL;
        screenLayout = size | SCREENLAYOUT_LAYOUTDIR_LTR | SCREENLAYOUT_LONG_NO;
        uiMode = UI_MODE_TYPE_NORMAL | (isDark ? UI_MODE_NIGHT_YES : UI_MODE_NIGHT_NO);
    }

    public int diff(Configuration other) {
        int result = fontScale != other.fontScale ? 0x40000000 : 0;
        result |= !locale.equals(other.locale) ? 4 : 0;
        result |= orientation != other.orientation ? 0x80 : 0;
        result |= uiMode != other.uiMode ? 0x200 : 0;
        result |= screenLayout != other.screenLayout ? 0x100 : 0;
        result |= screenWidthDp != other.screenWidthDp || screenHeightDp != other.screenHeightDp ? 0x400 : 0;
        result |= smallestScreenWidthDp != other.smallestScreenWidthDp ? 0x800 : 0;
        return result | (densityDpi != other.densityDpi ? 0x1000 : 0);
    }

    public int updateFrom(Configuration other) {
        int result = diff(other);
        if (other.locale != null) {
            locale = other.locale;
        }
        if (other.densityDpi != 0) {
            densityDpi = other.densityDpi;
        }
        if (other.uiMode != 0) {
            uiMode = other.uiMode;
        }
        if (other.fontScale > 0) {
            fontScale = other.fontScale;
        }
        return result;
    }

    public static boolean needNewResources(int changes, int wanted) {
        return (changes & (wanted | 0x40000000)) != 0;
    }

    public boolean isLayoutSizeAtLeast(int size) {
        return (screenLayout & SCREENLAYOUT_SIZE_MASK) >= size;
    }

    public android.os.LocaleList getLocales() {
        return new android.os.LocaleList(locale);
    }

    public void setLocales(android.os.LocaleList locales) {
        locale = locales.get(0);
    }

    public void setLocale(Locale locale) {
        this.locale = locale;
    }

    public void setLayoutDirection(Locale locale) {
    }

    public int getLayoutDirection() {
        return 0;
    }

    public boolean isScreenRound() {
        return false;
    }

    public boolean isScreenHdr() {
        return false;
    }

    public boolean isScreenWideColorGamut() {
        return false;
    }

    public boolean isNightModeActive() {
        return (uiMode & UI_MODE_NIGHT_MASK) == UI_MODE_NIGHT_YES;
    }

    @Override
    public int compareTo(Configuration other) {
        return diff(other);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Configuration && diff((Configuration) other) == 0;
    }

    @Override
    public int hashCode() {
        return screenWidthDp * 31 + screenHeightDp + uiMode;
    }

    @Override
    public String toString() {
        return "{" + fontScale + " " + locale + " sw" + smallestScreenWidthDp + "dp w" + screenWidthDp + "dp h"
                + screenHeightDp + "dp " + densityDpi + "dpi}";
    }

    @Override
    public int describeContents() {
        return 0;
    }

    @Override
    public void writeToParcel(android.os.Parcel parcel, int flags) {
        parcel.writeValue(new Configuration(this));
    }
}
