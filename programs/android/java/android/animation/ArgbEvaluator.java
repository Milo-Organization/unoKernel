package android.animation;

public class ArgbEvaluator implements TypeEvaluator {
    private static float straight(int part) {
        return (float) Math.pow(part / 255f, 2.2);
    }

    private static int curved(float part) {
        return Math.round((float) Math.pow(part, 1 / 2.2) * 255);
    }

    @Override
    public Object evaluate(float share, Object start, Object end) {
        int one = (Integer) start;
        int two = (Integer) end;
        int alpha = Math.round((one >>> 24) + share * ((two >>> 24) - (one >>> 24)));
        int result = alpha << 24;
        for (int shift = 0; shift <= 16; shift += 8) {
            float from = straight(one >> shift & 0xFF);
            float to = straight(two >> shift & 0xFF);
            result |= curved(from + share * (to - from)) << shift;
        }
        return result;
    }
}
