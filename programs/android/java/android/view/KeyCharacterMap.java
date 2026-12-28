package android.view;

public class KeyCharacterMap {
    public static final int BUILT_IN_KEYBOARD = 0;
    public static final int VIRTUAL_KEYBOARD = -1;
    public static final int ALPHA = 3;
    public static final int FULL = 4;
    public static final int COMBINING_ACCENT = 0x80000000;
    public static final int COMBINING_ACCENT_MASK = 0x7FFFFFFF;
    private static final String SHIFTED = ")!@#$%^&*(";

    public static KeyCharacterMap load(int device) {
        return new KeyCharacterMap();
    }

    public int get(int code, int held) {
        boolean isBig = (held & KeyEvent.META_SHIFT_ON) != 0;
        if (code >= KeyEvent.KEYCODE_A && code <= KeyEvent.KEYCODE_Z) {
            boolean isCapital = isBig != ((held & KeyEvent.META_CAPS_LOCK_ON) != 0);
            return (isCapital ? 'A' : 'a') + code - KeyEvent.KEYCODE_A;
        }
        if (code >= KeyEvent.KEYCODE_0 && code <= KeyEvent.KEYCODE_9) {
            return isBig ? SHIFTED.charAt(code - KeyEvent.KEYCODE_0) : '0' + code - KeyEvent.KEYCODE_0;
        }
        switch (code) {
            case KeyEvent.KEYCODE_SPACE:
                return ' ';
            case KeyEvent.KEYCODE_ENTER:
            case KeyEvent.KEYCODE_NUMPAD_ENTER:
                return '\n';
            case KeyEvent.KEYCODE_COMMA:
                return isBig ? '<' : ',';
            case KeyEvent.KEYCODE_PERIOD:
                return isBig ? '>' : '.';
            case KeyEvent.KEYCODE_MINUS:
                return isBig ? '_' : '-';
            case KeyEvent.KEYCODE_EQUALS:
                return isBig ? '+' : '=';
            case KeyEvent.KEYCODE_SLASH:
                return isBig ? '?' : '/';
            default:
                return 0;
        }
    }

    public char getDisplayLabel(int code) {
        return (char) get(code, KeyEvent.META_SHIFT_ON);
    }

    public char getNumber(int code) {
        return code >= KeyEvent.KEYCODE_0 && code <= KeyEvent.KEYCODE_9 ? (char) ('0' + code - KeyEvent.KEYCODE_0)
                : 0;
    }

    public boolean isPrintingKey(int code) {
        return get(code, 0) > ' ';
    }

    public static boolean deviceHasKey(int code) {
        return true;
    }

    public static int getDeadChar(int accent, int letter) {
        return 0;
    }

    public int getKeyboardType() {
        return FULL;
    }

    /** The keys that one has to press for a text. */
    public KeyEvent[] getEvents(char[] text) {
        java.util.List<KeyEvent> events = new java.util.ArrayList<>();
        for (char letter : text) {
            for (int code = 1; code < 80; code++) {
                boolean isBig = get(code, KeyEvent.META_SHIFT_ON) == letter;
                if (isBig || get(code, 0) == letter) {
                    int held = isBig ? KeyEvent.META_SHIFT_ON : 0;
                    long now = android.os.SystemClock.uptimeMillis();
                    events.add(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, code, 0, held));
                    events.add(new KeyEvent(now, now, KeyEvent.ACTION_UP, code, 0, held));
                    break;
                }
            }
        }
        return events.toArray(new KeyEvent[0]);
    }
}
