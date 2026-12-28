package java.lang;

public final class Math {
    public static final double E = 2.718281828459045;
    public static final double PI = 3.141592653589793;
    private static java.util.Random numbers;

    private Math() {
    }

    public static native double sin(double value);

    public static native double cos(double value);

    public static native double tan(double value);

    public static native double asin(double value);

    public static native double acos(double value);

    public static native double atan(double value);

    public static native double atan2(double y, double x);

    public static native double sinh(double value);

    public static native double cosh(double value);

    public static native double tanh(double value);

    public static native double exp(double value);

    public static native double expm1(double value);

    public static native double log(double value);

    public static native double log10(double value);

    public static native double log1p(double value);

    public static native double pow(double value, double power);

    public static native double sqrt(double value);

    public static native double cbrt(double value);

    public static native double hypot(double x, double y);

    public static native double floor(double value);

    public static native double ceil(double value);

    public static native double rint(double value);

    public static synchronized double random() {
        if (numbers == null) {
            numbers = new java.util.Random();
        }
        return numbers.nextDouble();
    }

    public static long round(double value) {
        return (long) floor(value + 0.5);
    }

    public static int round(float value) {
        return (int) floor(value + 0.5);
    }

    public static int abs(int value) {
        return value < 0 ? -value : value;
    }

    public static long abs(long value) {
        return value < 0 ? -value : value;
    }

    public static float abs(float value) {
        return Float.intBitsToFloat(Float.floatToRawIntBits(value) & 0x7fffffff);
    }

    public static double abs(double value) {
        return Double.longBitsToDouble(Double.doubleToRawLongBits(value) & 0x7fffffffffffffffL);
    }

    public static int max(int one, int two) {
        return one > two ? one : two;
    }

    public static long max(long one, long two) {
        return one > two ? one : two;
    }

    public static float max(float one, float two) {
        return one != one ? one : one == 0 && two == 0 ? one + two : one > two ? one : two;
    }

    public static double max(double one, double two) {
        return one != one ? one : one == 0 && two == 0 ? one + two : one > two ? one : two;
    }

    public static int min(int one, int two) {
        return one < two ? one : two;
    }

    public static long min(long one, long two) {
        return one < two ? one : two;
    }

    public static float min(float one, float two) {
        return one != one ? one : one == 0 && two == 0 ? -(-one - two) : one < two ? one : two;
    }

    public static double min(double one, double two) {
        return one != one ? one : one == 0 && two == 0 ? -(-one - two) : one < two ? one : two;
    }

    public static double signum(double value) {
        return value > 0 ? 1 : value < 0 ? -1 : value;
    }

    public static float signum(float value) {
        return value > 0 ? 1 : value < 0 ? -1 : value;
    }

    public static double toRadians(double degrees) {
        return degrees / 180.0 * PI;
    }

    public static double toDegrees(double radians) {
        return radians * 180.0 / PI;
    }

    public static int floorDiv(int one, int two) {
        int result = one / two;
        return (one ^ two) < 0 && result * two != one ? result - 1 : result;
    }

    public static long floorDiv(long one, long two) {
        long result = one / two;
        return (one ^ two) < 0 && result * two != one ? result - 1 : result;
    }

    public static int floorMod(int one, int two) {
        return one - floorDiv(one, two) * two;
    }

    public static long floorMod(long one, long two) {
        return one - floorDiv(one, two) * two;
    }

    private static ArithmeticException tooLarge() {
        return new ArithmeticException("the number gets too large");
    }

    public static int toIntExact(long value) {
        if ((int) value != value) {
            throw tooLarge();
        }
        return (int) value;
    }

    public static int addExact(int one, int two) {
        return toIntExact((long) one + two);
    }

    public static int subtractExact(int one, int two) {
        return toIntExact((long) one - two);
    }

    public static int multiplyExact(int one, int two) {
        return toIntExact((long) one * two);
    }

    public static long addExact(long one, long two) {
        long result = one + two;
        if (((one ^ result) & (two ^ result)) < 0) {
            throw tooLarge();
        }
        return result;
    }

    public static long subtractExact(long one, long two) {
        long result = one - two;
        if (((one ^ two) & (one ^ result)) < 0) {
            throw tooLarge();
        }
        return result;
    }

    public static long multiplyExact(long one, long two) {
        long result = one * two;
        if (one != 0 && (result / one != two || (one == -1 && two == Long.MIN_VALUE))) {
            throw tooLarge();
        }
        return result;
    }

    public static double copySign(double value, double sign) {
        return Double.longBitsToDouble(Double.doubleToRawLongBits(value) & Long.MAX_VALUE
                | Double.doubleToRawLongBits(sign) & Long.MIN_VALUE);
    }

    public static float copySign(float value, float sign) {
        return Float.intBitsToFloat(Float.floatToRawIntBits(value) & 0x7fffffff
                | Float.floatToRawIntBits(sign) & 0x80000000);
    }

    public static double ulp(double value) {
        double own = abs(value);
        return Double.longBitsToDouble(Double.doubleToRawLongBits(own) + 1) - own;
    }

    public static float ulp(float value) {
        float own = abs(value);
        return Float.intBitsToFloat(Float.floatToRawIntBits(own) + 1) - own;
    }

    public static double nextUp(double value) {
        return value + (value == 0 ? Double.MIN_VALUE : ulp(value));
    }

    public static int getExponent(double value) {
        return (int) (Double.doubleToRawLongBits(value) >> 52 & 0x7ff) - 1023;
    }

    public static int getExponent(float value) {
        return (Float.floatToRawIntBits(value) >> 23 & 0xff) - 127;
    }
}
