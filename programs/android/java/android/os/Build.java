package android.os;

public class Build {
    public static final String UNKNOWN = "unknown";
    public static final String ID = "UNO1";
    public static final String DISPLAY = "miloOS";
    public static final String PRODUCT = "miloOS";
    public static final String DEVICE = "miloOS";
    public static final String BOARD = "pc";
    public static final String MANUFACTURER = "Milo";
    public static final String BRAND = "Milo";
    public static final String MODEL = "miloOS PC";
    public static final String HARDWARE = "pc";
    public static final String HOST = "milo";
    public static final String USER = "milo";
    public static final String TAGS = "release-keys";
    public static final String TYPE = "user";
    public static final String SERIAL = UNKNOWN;
    public static final String BOOTLOADER = UNKNOWN;
    public static final String CPU_ABI = "x86_64";
    public static final String CPU_ABI2 = "";
    public static final String FINGERPRINT = "Milo/miloOS/pc:15/UNO1/1:user/release-keys";
    public static final String[] SUPPORTED_ABIS = {"x86_64"};
    public static final String[] SUPPORTED_64_BIT_ABIS = {"x86_64"};
    public static final String[] SUPPORTED_32_BIT_ABIS = {};
    public static final long TIME = 1766700000000L;

    public static String getRadioVersion() {
        return null;
    }

    public static String getSerial() {
        return UNKNOWN;
    }

    public static class VERSION {
        public static final int SDK_INT = 35;
        public static final String SDK = "35";
        public static final String RELEASE = "15";
        public static final String RELEASE_OR_CODENAME = "15";
        public static final String CODENAME = "REL";
        public static final String INCREMENTAL = "1";
        public static final String BASE_OS = "";
        public static final String SECURITY_PATCH = "2026-12-01";
        public static final int PREVIEW_SDK_INT = 0;
    }

    public static class VERSION_CODES {
        public static final int BASE = 1;
        public static final int GINGERBREAD = 9;
        public static final int HONEYCOMB = 11;
        public static final int ICE_CREAM_SANDWICH = 14;
        public static final int JELLY_BEAN = 16;
        public static final int KITKAT = 19;
        public static final int LOLLIPOP = 21;
        public static final int M = 23;
        public static final int N = 24;
        public static final int O = 26;
        public static final int P = 28;
        public static final int Q = 29;
        public static final int R = 30;
        public static final int S = 31;
        public static final int S_V2 = 32;
        public static final int TIRAMISU = 33;
        public static final int UPSIDE_DOWN_CAKE = 34;
        public static final int VANILLA_ICE_CREAM = 35;
        public static final int CUR_DEVELOPMENT = 10000;
    }
}
