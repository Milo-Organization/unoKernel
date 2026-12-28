package android.content.pm;

public class ConfigurationInfo {
    public int reqTouchScreen;
    public int reqKeyboardType;
    public int reqNavigation;
    public int reqInputFeatures;
    public int reqGlEsVersion;

    public String getGlEsVersion() {
        return "0.0";
    }
}
