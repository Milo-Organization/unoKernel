package uno;

import android.view.KeyEvent;

/** Which key of Android is which key of the keyboard. */
final class Keys {
    private static final int EXTENDED = 0x100;
    private static final int[] PLAIN = new int[0x60];
    private static final int[] MORE = new int[0x60];

    static {
        PLAIN[0x01] = KeyEvent.KEYCODE_ESCAPE;
        for (int i = 0; i < 9; i++) {
            PLAIN[0x02 + i] = KeyEvent.KEYCODE_1 + i;
        }
        PLAIN[0x0B] = KeyEvent.KEYCODE_0;
        PLAIN[0x0C] = KeyEvent.KEYCODE_MINUS;
        PLAIN[0x0D] = KeyEvent.KEYCODE_EQUALS;
        PLAIN[0x0E] = KeyEvent.KEYCODE_DEL;
        PLAIN[0x0F] = KeyEvent.KEYCODE_TAB;
        row(0x10, "QWERTYUIOP");
        PLAIN[0x1A] = KeyEvent.KEYCODE_LEFT_BRACKET;
        PLAIN[0x1B] = KeyEvent.KEYCODE_RIGHT_BRACKET;
        PLAIN[0x1C] = KeyEvent.KEYCODE_ENTER;
        PLAIN[0x1D] = KeyEvent.KEYCODE_CTRL_LEFT;
        row(0x1E, "ASDFGHJKL");
        PLAIN[0x27] = KeyEvent.KEYCODE_SEMICOLON;
        PLAIN[0x28] = KeyEvent.KEYCODE_APOSTROPHE;
        PLAIN[0x29] = KeyEvent.KEYCODE_GRAVE;
        PLAIN[0x2A] = KeyEvent.KEYCODE_SHIFT_LEFT;
        PLAIN[0x2B] = KeyEvent.KEYCODE_BACKSLASH;
        row(0x2C, "ZXCVBNM");
        PLAIN[0x33] = KeyEvent.KEYCODE_COMMA;
        PLAIN[0x34] = KeyEvent.KEYCODE_PERIOD;
        PLAIN[0x35] = KeyEvent.KEYCODE_SLASH;
        PLAIN[0x36] = KeyEvent.KEYCODE_SHIFT_RIGHT;
        PLAIN[0x37] = KeyEvent.KEYCODE_NUMPAD_MULTIPLY;
        PLAIN[0x38] = KeyEvent.KEYCODE_ALT_LEFT;
        PLAIN[0x39] = KeyEvent.KEYCODE_SPACE;
        PLAIN[0x3A] = KeyEvent.KEYCODE_CAPS_LOCK;
        for (int i = 0; i < 10; i++) {
            PLAIN[0x3B + i] = KeyEvent.KEYCODE_F1 + i;
        }
        PLAIN[0x45] = KeyEvent.KEYCODE_NUM_LOCK;
        PLAIN[0x46] = KeyEvent.KEYCODE_SCROLL_LOCK;
        for (int i = 0; i < 3; i++) {
            PLAIN[0x47 + i] = KeyEvent.KEYCODE_NUMPAD_7 + i;
            PLAIN[0x4B + i] = KeyEvent.KEYCODE_NUMPAD_4 + i;
            PLAIN[0x4F + i] = KeyEvent.KEYCODE_NUMPAD_1 + i;
        }
        PLAIN[0x4A] = KeyEvent.KEYCODE_NUMPAD_SUBTRACT;
        PLAIN[0x4E] = KeyEvent.KEYCODE_NUMPAD_ADD;
        PLAIN[0x52] = KeyEvent.KEYCODE_NUMPAD_0;
        PLAIN[0x53] = KeyEvent.KEYCODE_NUMPAD_DOT;
        PLAIN[0x56] = KeyEvent.KEYCODE_BACKSLASH;
        PLAIN[0x57] = KeyEvent.KEYCODE_F11;
        PLAIN[0x58] = KeyEvent.KEYCODE_F12;
        MORE[0x1C] = KeyEvent.KEYCODE_NUMPAD_ENTER;
        MORE[0x1D] = KeyEvent.KEYCODE_CTRL_RIGHT;
        MORE[0x35] = KeyEvent.KEYCODE_NUMPAD_DIVIDE;
        MORE[0x38] = KeyEvent.KEYCODE_ALT_RIGHT;
        MORE[0x47] = KeyEvent.KEYCODE_MOVE_HOME;
        MORE[0x48] = KeyEvent.KEYCODE_DPAD_UP;
        MORE[0x49] = KeyEvent.KEYCODE_PAGE_UP;
        MORE[0x4B] = KeyEvent.KEYCODE_DPAD_LEFT;
        MORE[0x4D] = KeyEvent.KEYCODE_DPAD_RIGHT;
        MORE[0x4F] = KeyEvent.KEYCODE_MOVE_END;
        MORE[0x50] = KeyEvent.KEYCODE_DPAD_DOWN;
        MORE[0x51] = KeyEvent.KEYCODE_PAGE_DOWN;
        MORE[0x52] = KeyEvent.KEYCODE_INSERT;
        MORE[0x53] = KeyEvent.KEYCODE_FORWARD_DEL;
        MORE[0x5B] = KeyEvent.KEYCODE_META_LEFT;
        MORE[0x5C] = KeyEvent.KEYCODE_META_RIGHT;
        MORE[0x5D] = KeyEvent.KEYCODE_MENU;
    }

    private Keys() {
    }

    private static void row(int start, String letters) {
        for (int i = 0; i < letters.length(); i++) {
            PLAIN[start + i] = KeyEvent.KEYCODE_A + letters.charAt(i) - 'A';
        }
    }

    static int code(int key) {
        int[] table = (key & EXTENDED) != 0 ? MORE : PLAIN;
        int place = key & 0xFF;
        return place < table.length ? table[place] : KeyEvent.KEYCODE_UNKNOWN;
    }

    /** What is held down, from the bits of the kernel. */
    static int held(int held) {
        return ((held & 1) != 0 ? KeyEvent.META_SHIFT_ON | KeyEvent.META_SHIFT_LEFT_ON : 0)
                | ((held & 2) != 0 ? KeyEvent.META_CTRL_ON | KeyEvent.META_CTRL_LEFT_ON : 0)
                | ((held & 4) != 0 ? KeyEvent.META_ALT_ON | KeyEvent.META_ALT_LEFT_ON : 0)
                | ((held & 8) != 0 ? KeyEvent.META_META_ON | KeyEvent.META_META_LEFT_ON : 0)
                | ((held & 16) != 0 ? KeyEvent.META_CAPS_LOCK_ON : 0);
    }
}
