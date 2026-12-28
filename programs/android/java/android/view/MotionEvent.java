package android.view;

import android.graphics.Matrix;

/** What the mouse does, told the way that a finger on a screen does it. */
public final class MotionEvent extends InputEvent {
    public static final int ACTION_BUTTON_PRESS = 11;
    public static final int ACTION_BUTTON_RELEASE = 12;
    public static final int ACTION_CANCEL = 3;
    public static final int ACTION_DOWN = 0;
    public static final int ACTION_HOVER_ENTER = 9;
    public static final int ACTION_HOVER_EXIT = 10;
    public static final int ACTION_HOVER_MOVE = 7;
    public static final int ACTION_MASK = 255;
    public static final int ACTION_MOVE = 2;
    public static final int ACTION_OUTSIDE = 4;
    public static final int ACTION_POINTER_1_DOWN = 5;
    public static final int ACTION_POINTER_1_UP = 6;
    public static final int ACTION_POINTER_2_DOWN = 261;
    public static final int ACTION_POINTER_2_UP = 262;
    public static final int ACTION_POINTER_3_DOWN = 517;
    public static final int ACTION_POINTER_3_UP = 518;
    public static final int ACTION_POINTER_DOWN = 5;
    public static final int ACTION_POINTER_ID_MASK = 65280;
    public static final int ACTION_POINTER_ID_SHIFT = 8;
    public static final int ACTION_POINTER_INDEX_MASK = 65280;
    public static final int ACTION_POINTER_INDEX_SHIFT = 8;
    public static final int ACTION_POINTER_UP = 6;
    public static final int ACTION_SCROLL = 8;
    public static final int ACTION_UP = 1;
    public static final int AXIS_BRAKE = 23;
    public static final int AXIS_DISTANCE = 24;
    public static final int AXIS_GAS = 22;
    public static final int AXIS_GENERIC_1 = 32;
    public static final int AXIS_GENERIC_10 = 41;
    public static final int AXIS_GENERIC_11 = 42;
    public static final int AXIS_GENERIC_12 = 43;
    public static final int AXIS_GENERIC_13 = 44;
    public static final int AXIS_GENERIC_14 = 45;
    public static final int AXIS_GENERIC_15 = 46;
    public static final int AXIS_GENERIC_16 = 47;
    public static final int AXIS_GENERIC_2 = 33;
    public static final int AXIS_GENERIC_3 = 34;
    public static final int AXIS_GENERIC_4 = 35;
    public static final int AXIS_GENERIC_5 = 36;
    public static final int AXIS_GENERIC_6 = 37;
    public static final int AXIS_GENERIC_7 = 38;
    public static final int AXIS_GENERIC_8 = 39;
    public static final int AXIS_GENERIC_9 = 40;
    public static final int AXIS_GESTURE_PINCH_SCALE_FACTOR = 52;
    public static final int AXIS_GESTURE_SCROLL_X_DISTANCE = 50;
    public static final int AXIS_GESTURE_SCROLL_Y_DISTANCE = 51;
    public static final int AXIS_GESTURE_X_OFFSET = 48;
    public static final int AXIS_GESTURE_Y_OFFSET = 49;
    public static final int AXIS_HAT_X = 15;
    public static final int AXIS_HAT_Y = 16;
    public static final int AXIS_HSCROLL = 10;
    public static final int AXIS_LTRIGGER = 17;
    public static final int AXIS_ORIENTATION = 8;
    public static final int AXIS_PRESSURE = 2;
    public static final int AXIS_RELATIVE_X = 27;
    public static final int AXIS_RELATIVE_Y = 28;
    public static final int AXIS_RTRIGGER = 18;
    public static final int AXIS_RUDDER = 20;
    public static final int AXIS_RX = 12;
    public static final int AXIS_RY = 13;
    public static final int AXIS_RZ = 14;
    public static final int AXIS_SCROLL = 26;
    public static final int AXIS_SIZE = 3;
    public static final int AXIS_THROTTLE = 19;
    public static final int AXIS_TILT = 25;
    public static final int AXIS_TOOL_MAJOR = 6;
    public static final int AXIS_TOOL_MINOR = 7;
    public static final int AXIS_TOUCH_MAJOR = 4;
    public static final int AXIS_TOUCH_MINOR = 5;
    public static final int AXIS_VSCROLL = 9;
    public static final int AXIS_WHEEL = 21;
    public static final int AXIS_X = 0;
    public static final int AXIS_Y = 1;
    public static final int AXIS_Z = 11;
    public static final int BUTTON_BACK = 8;
    public static final int BUTTON_FORWARD = 16;
    public static final int BUTTON_PRIMARY = 1;
    public static final int BUTTON_SECONDARY = 2;
    public static final int BUTTON_STYLUS_PRIMARY = 32;
    public static final int BUTTON_STYLUS_SECONDARY = 64;
    public static final int BUTTON_TERTIARY = 4;
    public static final int CLASSIFICATION_AMBIGUOUS_GESTURE = 1;
    public static final int CLASSIFICATION_DEEP_PRESS = 2;
    public static final int CLASSIFICATION_NONE = 0;
    public static final int CLASSIFICATION_PINCH = 5;
    public static final int CLASSIFICATION_TWO_FINGER_SWIPE = 3;
    public static final int EDGE_BOTTOM = 2;
    public static final int EDGE_LEFT = 4;
    public static final int EDGE_RIGHT = 8;
    public static final int EDGE_TOP = 1;
    public static final int FLAG_CANCELED = 32;
    public static final int FLAG_WINDOW_IS_OBSCURED = 1;
    public static final int FLAG_WINDOW_IS_PARTIALLY_OBSCURED = 2;
    public static final int INVALID_POINTER_ID = -1;
    public static final int TOOL_TYPE_ERASER = 4;
    public static final int TOOL_TYPE_FINGER = 1;
    public static final int TOOL_TYPE_MOUSE = 3;
    public static final int TOOL_TYPE_STYLUS = 2;
    public static final int TOOL_TYPE_UNKNOWN = 0;

    public static final class PointerCoords {
        public float x;
        public float y;
        public float pressure;
        public float size;
        public float toolMajor;
        public float toolMinor;
        public float touchMajor;
        public float touchMinor;
        public float orientation;

        public void clear() {
            copyFrom(new PointerCoords());
        }

        public void copyFrom(PointerCoords other) {
            x = other.x;
            y = other.y;
            pressure = other.pressure;
            size = other.size;
        }

        public float getAxisValue(int axis) {
            return axis == AXIS_X ? x : axis == AXIS_Y ? y : axis == AXIS_PRESSURE ? pressure : 0;
        }

        public void setAxisValue(int axis, float value) {
            if (axis == AXIS_X) {
                x = value;
            } else if (axis == AXIS_Y) {
                y = value;
            } else if (axis == AXIS_PRESSURE) {
                pressure = value;
            }
        }
    }

    public static final class PointerProperties {
        public int id;
        public int toolType;

        public void clear() {
            id = INVALID_POINTER_ID;
            toolType = TOOL_TYPE_UNKNOWN;
        }

        public void copyFrom(PointerProperties other) {
            id = other.id;
            toolType = other.toolType;
        }
    }

    private int action;
    private long down;
    private float[] xs = new float[1];
    private float[] ys = new float[1];
    private int[] ids = new int[1];
    private float rawX;
    private float rawY;
    private float scrollX;
    private float scrollY;
    private int held;
    private int buttons;
    private int actionButton;
    private int flags;

    private MotionEvent() {
        source = InputDevice.SOURCE_TOUCHSCREEN;
    }

    public static MotionEvent obtain(long down, long time, int action, float x, float y, int held) {
        MotionEvent event = new MotionEvent();
        event.down = down;
        event.time = time;
        event.action = action;
        event.xs[0] = x;
        event.ys[0] = y;
        event.rawX = x;
        event.rawY = y;
        event.held = held;
        return event;
    }

    public static MotionEvent obtain(long down, long time, int action, float x, float y, float pressure, float size,
            int held, float precisionX, float precisionY, int device, int edges) {
        return obtain(down, time, action, x, y, held);
    }

    public static MotionEvent obtain(long down, long time, int action, int count, PointerProperties[] properties,
            PointerCoords[] places, int held, int buttons, float precisionX, float precisionY, int device, int edges,
            int source, int flags) {
        MotionEvent event = obtain(down, time, action, places[0].x, places[0].y, held);
        event.xs = new float[count];
        event.ys = new float[count];
        event.ids = new int[count];
        for (int i = 0; i < count; i++) {
            event.xs[i] = places[i].x;
            event.ys[i] = places[i].y;
            event.ids[i] = properties[i].id;
        }
        event.buttons = buttons;
        event.source = source;
        event.flags = flags;
        return event;
    }

    public static MotionEvent obtain(MotionEvent other) {
        MotionEvent event = new MotionEvent();
        event.source = other.source;
        event.time = other.time;
        event.action = other.action;
        event.down = other.down;
        event.xs = other.xs.clone();
        event.ys = other.ys.clone();
        event.ids = other.ids.clone();
        event.rawX = other.rawX;
        event.rawY = other.rawY;
        event.scrollX = other.scrollX;
        event.scrollY = other.scrollY;
        event.held = other.held;
        event.buttons = other.buttons;
        event.actionButton = other.actionButton;
        event.flags = other.flags;
        return event;
    }

    public static MotionEvent obtainNoHistory(MotionEvent other) {
        return obtain(other);
    }

    /** One of the real mouse. */
    static MotionEvent ofMouse(long down, long time, int action, float x, float y, int held, int buttons,
            float scroll) {
        MotionEvent event = obtain(down, time, action, x, y, held);
        event.source = InputDevice.SOURCE_MOUSE;
        event.buttons = buttons;
        event.scrollY = scroll;
        return event;
    }

    public void recycle() {
    }

    public int getAction() {
        return action;
    }

    public void setAction(int action) {
        this.action = action;
    }

    public int getActionMasked() {
        return action & ACTION_MASK;
    }

    public int getActionIndex() {
        return (action & ACTION_POINTER_INDEX_MASK) >> ACTION_POINTER_INDEX_SHIFT;
    }

    public long getDownTime() {
        return down;
    }

    public long getEventTimeNanos() {
        return time * 1000000;
    }

    public int getFlags() {
        return flags;
    }

    public int getEdgeFlags() {
        return 0;
    }

    public void setEdgeFlags(int flags) {
    }

    public int getMetaState() {
        return held;
    }

    public int getButtonState() {
        return buttons;
    }

    public int getActionButton() {
        return actionButton;
    }

    public boolean isButtonPressed(int button) {
        return button != 0 && (buttons & button) == button;
    }

    public int getClassification() {
        return CLASSIFICATION_NONE;
    }

    public int getPointerCount() {
        return xs.length;
    }

    public int getPointerId(int index) {
        return ids[index];
    }

    public int findPointerIndex(int id) {
        for (int i = 0; i < ids.length; i++) {
            if (ids[i] == id) {
                return i;
            }
        }
        return -1;
    }

    public int getToolType(int index) {
        return source == InputDevice.SOURCE_MOUSE ? TOOL_TYPE_MOUSE : TOOL_TYPE_FINGER;
    }

    public float getX() {
        return xs[0];
    }

    public float getY() {
        return ys[0];
    }

    public float getX(int index) {
        return xs[index];
    }

    public float getY(int index) {
        return ys[index];
    }

    public float getRawX() {
        return rawX;
    }

    public float getRawY() {
        return rawY;
    }

    public float getRawX(int index) {
        return rawX + xs[index] - xs[0];
    }

    public float getRawY(int index) {
        return rawY + ys[index] - ys[0];
    }

    public float getPressure() {
        return 1;
    }

    public float getPressure(int index) {
        return 1;
    }

    public float getSize() {
        return 0;
    }

    public float getSize(int index) {
        return 0;
    }

    public float getTouchMajor() {
        return 0;
    }

    public float getTouchMajor(int index) {
        return 0;
    }

    public float getTouchMinor() {
        return 0;
    }

    public float getTouchMinor(int index) {
        return 0;
    }

    public float getToolMajor() {
        return 0;
    }

    public float getToolMajor(int index) {
        return 0;
    }

    public float getOrientation() {
        return 0;
    }

    public float getOrientation(int index) {
        return 0;
    }

    public float getXPrecision() {
        return 1;
    }

    public float getYPrecision() {
        return 1;
    }

    public float getAxisValue(int axis) {
        return getAxisValue(axis, 0);
    }

    public float getAxisValue(int axis, int index) {
        switch (axis) {
            case AXIS_X:
                return xs[index];
            case AXIS_Y:
                return ys[index];
            case AXIS_PRESSURE:
                return 1;
            case AXIS_VSCROLL:
                return scrollY;
            case AXIS_HSCROLL:
                return scrollX;
            default:
                return 0;
        }
    }

    public void getPointerCoords(int index, PointerCoords result) {
        result.clear();
        result.x = xs[index];
        result.y = ys[index];
        result.pressure = 1;
    }

    public void getPointerProperties(int index, PointerProperties result) {
        result.id = ids[index];
        result.toolType = getToolType(index);
    }

    public int getHistorySize() {
        return 0;
    }

    public float getHistoricalX(int place) {
        return xs[0];
    }

    public float getHistoricalY(int place) {
        return ys[0];
    }

    public float getHistoricalX(int index, int place) {
        return xs[index];
    }

    public float getHistoricalY(int index, int place) {
        return ys[index];
    }

    public long getHistoricalEventTime(int place) {
        return time;
    }

    public float getHistoricalPressure(int place) {
        return 1;
    }

    public void offsetLocation(float x, float y) {
        for (int i = 0; i < xs.length; i++) {
            xs[i] += x;
            ys[i] += y;
        }
    }

    public void setLocation(float x, float y) {
        offsetLocation(x - xs[0], y - ys[0]);
    }

    public void transform(Matrix matrix) {
        float[] place = new float[2];
        for (int i = 0; i < xs.length; i++) {
            place[0] = xs[i];
            place[1] = ys[i];
            matrix.mapPoints(place);
            xs[i] = place[0];
            ys[i] = place[1];
        }
    }

    public void addBatch(long time, float x, float y, float pressure, float size, int held) {
        this.time = time;
        xs[0] = x;
        ys[0] = y;
    }

    public static String actionToString(int action) {
        String[] names = {"ACTION_DOWN", "ACTION_UP", "ACTION_MOVE", "ACTION_CANCEL", "ACTION_OUTSIDE",
            "ACTION_POINTER_DOWN", "ACTION_POINTER_UP", "ACTION_HOVER_MOVE", "ACTION_SCROLL", "ACTION_HOVER_ENTER",
            "ACTION_HOVER_EXIT", "ACTION_BUTTON_PRESS", "ACTION_BUTTON_RELEASE"};
        int masked = action & ACTION_MASK;
        return masked < names.length ? names[masked] : Integer.toString(action);
    }

    public static String axisToString(int axis) {
        return Integer.toString(axis);
    }

    @Override
    public String toString() {
        return "MotionEvent { action=" + actionToString(action) + ", x[0]=" + xs[0] + ", y[0]=" + ys[0] + " }";
    }
}
