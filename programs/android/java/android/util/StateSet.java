package android.util;

public class StateSet {
    public static final int[] WILD_CARD = new int[0];
    public static final int[] NOTHING = {0};

    private StateSet() {
    }

    /** Whether something with some states fits. Negative numbers must not be there. */
    public static boolean stateSetMatches(int[] wanted, int[] states) {
        if (states == null) {
            return wanted == null || wanted.length == 0;
        }
        for (int want : wanted) {
            if (want == 0) {
                break;
            }
            boolean isThere = false;
            for (int state : states) {
                isThere |= state == Math.abs(want);
            }
            if (isThere != want > 0) {
                return false;
            }
        }
        return true;
    }

    public static boolean stateSetMatches(int[] wanted, int state) {
        return stateSetMatches(wanted, new int[] {state});
    }

    public static boolean isWildCard(int[] states) {
        return states.length == 0 || states[0] == 0;
    }

    public static int[] trimStateSet(int[] states, int size) {
        return java.util.Arrays.copyOf(states, size);
    }
}
