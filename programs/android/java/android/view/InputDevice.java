package android.view;

public final class InputDevice {
    public static final int KEYBOARD_TYPE_ALPHABETIC = 2;
    public static final int KEYBOARD_TYPE_NONE = 0;
    public static final int KEYBOARD_TYPE_NON_ALPHABETIC = 1;
    public static final int SOURCE_ANY = -256;
    public static final int SOURCE_BLUETOOTH_STYLUS = 49154;
    public static final int SOURCE_CLASS_BUTTON = 1;
    public static final int SOURCE_CLASS_JOYSTICK = 16;
    public static final int SOURCE_CLASS_MASK = 255;
    public static final int SOURCE_CLASS_NONE = 0;
    public static final int SOURCE_CLASS_POINTER = 2;
    public static final int SOURCE_CLASS_POSITION = 8;
    public static final int SOURCE_CLASS_TRACKBALL = 4;
    public static final int SOURCE_DPAD = 513;
    public static final int SOURCE_GAMEPAD = 1025;
    public static final int SOURCE_HDMI = 33554433;
    public static final int SOURCE_JOYSTICK = 16777232;
    public static final int SOURCE_KEYBOARD = 257;
    public static final int SOURCE_MOUSE = 8194;
    public static final int SOURCE_MOUSE_RELATIVE = 131076;
    public static final int SOURCE_ROTARY_ENCODER = 4194304;
    public static final int SOURCE_SENSOR = 67108864;
    public static final int SOURCE_STYLUS = 16386;
    public static final int SOURCE_TOUCHPAD = 1048584;
    public static final int SOURCE_TOUCHSCREEN = 4098;
    public static final int SOURCE_TOUCH_NAVIGATION = 2097152;
    public static final int SOURCE_TRACKBALL = 65540;
    public static final int SOURCE_UNKNOWN = 0;

    private final int id;

    private InputDevice(int id) {
        this.id = id;
    }

    public static InputDevice getDevice(int id) {
        return id == 1 || id == 2 ? new InputDevice(id) : null;
    }

    public static int[] getDeviceIds() {
        return new int[] {1, 2};
    }

    public int getId() {
        return id;
    }

    public String getName() {
        return id == 1 ? "Keyboard" : "Mouse";
    }

    public String getDescriptor() {
        return getName();
    }

    public int getSources() {
        return id == 1 ? SOURCE_KEYBOARD : SOURCE_MOUSE;
    }

    public boolean supportsSource(int source) {
        return (getSources() & source) == source;
    }

    public int getKeyboardType() {
        return id == 1 ? KEYBOARD_TYPE_ALPHABETIC : KEYBOARD_TYPE_NONE;
    }

    public boolean isVirtual() {
        return false;
    }

    public boolean isExternal() {
        return false;
    }

    public KeyCharacterMap getKeyCharacterMap() {
        return KeyCharacterMap.load(id);
    }
}
