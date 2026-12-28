package android.view;

public class DragEvent {
    public static final int ACTION_DRAG_ENDED = 4;
    public static final int ACTION_DRAG_ENTERED = 5;
    public static final int ACTION_DRAG_EXITED = 6;
    public static final int ACTION_DRAG_LOCATION = 2;
    public static final int ACTION_DRAG_STARTED = 1;
    public static final int ACTION_DROP = 3;
    private final int action;
    private final float x;
    private final float y;
    private final Object state;
    private final android.content.ClipData data;
    private final boolean isFine;

    DragEvent(int action, float x, float y, Object state, android.content.ClipData data, boolean isFine) {
        this.action = action;
        this.x = x;
        this.y = y;
        this.state = state;
        this.data = data;
        this.isFine = isFine;
    }

    public int getAction() {
        return action;
    }

    public float getX() {
        return x;
    }

    public float getY() {
        return y;
    }

    public Object getLocalState() {
        return state;
    }

    public android.content.ClipData getClipData() {
        return action == ACTION_DROP ? data : null;
    }

    public android.content.ClipDescription getClipDescription() {
        return data == null ? null : data.getDescription();
    }

    public boolean getResult() {
        return isFine;
    }
}
