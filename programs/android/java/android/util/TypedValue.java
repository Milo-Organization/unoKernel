package android.util;

public class TypedValue {
    public static final int TYPE_NULL = 0x00;
    public static final int TYPE_REFERENCE = 0x01;
    public static final int TYPE_ATTRIBUTE = 0x02;
    public static final int TYPE_STRING = 0x03;
    public static final int TYPE_FLOAT = 0x04;
    public static final int TYPE_DIMENSION = 0x05;
    public static final int TYPE_FRACTION = 0x06;
    public static final int TYPE_FIRST_INT = 0x10;
    public static final int TYPE_INT_DEC = 0x10;
    public static final int TYPE_INT_HEX = 0x11;
    public static final int TYPE_INT_BOOLEAN = 0x12;
    public static final int TYPE_FIRST_COLOR_INT = 0x1C;
    public static final int TYPE_INT_COLOR_ARGB8 = 0x1C;
    public static final int TYPE_INT_COLOR_RGB8 = 0x1D;
    public static final int TYPE_INT_COLOR_ARGB4 = 0x1E;
    public static final int TYPE_INT_COLOR_RGB4 = 0x1F;
    public static final int TYPE_LAST_COLOR_INT = 0x1F;
    public static final int TYPE_LAST_INT = 0x1F;
    public static final int COMPLEX_UNIT_PX = 0;
    public static final int COMPLEX_UNIT_DIP = 1;
    public static final int COMPLEX_UNIT_SP = 2;
    public static final int COMPLEX_UNIT_PT = 3;
    public static final int COMPLEX_UNIT_IN = 4;
    public static final int COMPLEX_UNIT_MM = 5;
    public static final int COMPLEX_UNIT_FRACTION = 0;
    public static final int COMPLEX_UNIT_FRACTION_PARENT = 1;
    public static final int DENSITY_DEFAULT = 0;
    public static final int DENSITY_NONE = 0xFFFF;
    public static final int DATA_NULL_UNDEFINED = 0;
    public static final int DATA_NULL_EMPTY = 1;

    /** What the number has to be multiplied with, for each place of the point. */
    private static final float[] SCALES = {1f / (1 << 8), 1f / (1 << 15), 1f / (1 << 23), 1f / (1L << 31)};

    public int type;
    public CharSequence string;
    public int data;
    public int assetCookie;
    public int resourceId;
    public int density;
    public int changingConfigurations;

    public static float complexToFloat(int data) {
        return (data & 0xFFFFFF00) * SCALES[data >> 4 & 3];
    }

    public static float applyDimension(int unit, float value, DisplayMetrics metrics) {
        switch (unit) {
            case COMPLEX_UNIT_PX:
                return value;
            case COMPLEX_UNIT_DIP:
                return value * metrics.density;
            case COMPLEX_UNIT_SP:
                return value * metrics.scaledDensity;
            case COMPLEX_UNIT_PT:
                return value * metrics.xdpi / 72;
            case COMPLEX_UNIT_IN:
                return value * metrics.xdpi;
            case COMPLEX_UNIT_MM:
                return value * metrics.xdpi / 25.4f;
            default:
                return 0;
        }
    }

    public static float complexToDimension(int data, DisplayMetrics metrics) {
        return applyDimension(data & 15, complexToFloat(data), metrics);
    }

    public static int complexToDimensionPixelOffset(int data, DisplayMetrics metrics) {
        return (int) complexToDimension(data, metrics);
    }

    public static int complexToDimensionPixelSize(int data, DisplayMetrics metrics) {
        float value = complexToFloat(data);
        float size = applyDimension(data & 15, value, metrics);
        int whole = (int) (size >= 0 ? size + 0.5f : size - 0.5f);
        return whole != 0 || value == 0 ? whole : value > 0 ? 1 : -1;
    }

    public static float complexToFraction(int data, float base, float parentBase) {
        return complexToFloat(data) * ((data & 15) == COMPLEX_UNIT_FRACTION ? base : parentBase);
    }

    public final float getFloat() {
        return Float.intBitsToFloat(data);
    }

    public float getDimension(DisplayMetrics metrics) {
        return complexToDimension(data, metrics);
    }

    public float getFraction(float base, float parentBase) {
        return complexToFraction(data, base, parentBase);
    }

    public int getComplexUnit() {
        return data & 15;
    }

    public boolean isColorType() {
        return type >= TYPE_FIRST_COLOR_INT && type <= TYPE_LAST_COLOR_INT;
    }

    public static String coerceToString(int type, int data) {
        switch (type) {
            case TYPE_NULL:
                return null;
            case TYPE_REFERENCE:
                return "@" + data;
            case TYPE_ATTRIBUTE:
                return "?" + data;
            case TYPE_FLOAT:
                return Float.toString(Float.intBitsToFloat(data));
            case TYPE_DIMENSION:
                return complexToFloat(data) + new String[] {"px", "dip", "sp", "pt", "in", "mm"}[data & 15];
            case TYPE_FRACTION:
                return complexToFloat(data) * 100 + ((data & 15) == 0 ? "%" : "%p");
            case TYPE_INT_HEX:
                return "0x" + Integer.toHexString(data);
            case TYPE_INT_BOOLEAN:
                return data != 0 ? "true" : "false";
            default:
                return type >= TYPE_FIRST_COLOR_INT ? "#" + Integer.toHexString(data) : Integer.toString(data);
        }
    }

    public final CharSequence coerceToString() {
        return type == TYPE_STRING ? string : coerceToString(type, data);
    }

    public void setTo(TypedValue other) {
        type = other.type;
        string = other.string;
        data = other.data;
        assetCookie = other.assetCookie;
        resourceId = other.resourceId;
        density = other.density;
    }

    @Override
    public String toString() {
        return "TypedValue{t=0x" + Integer.toHexString(type) + "/d=0x" + Integer.toHexString(data) + " r=0x"
                + Integer.toHexString(resourceId) + "}";
    }
}
