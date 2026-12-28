package android.view;

import java.util.ArrayList;
import java.util.List;

/** Tells what happens to all views of a window. */
public final class ViewTreeObserver {
    public interface OnWindowAttachListener {
        void onWindowAttached();

        void onWindowDetached();
    }

    public interface OnWindowFocusChangeListener {
        void onWindowFocusChanged(boolean hasFocus);
    }

    public interface OnGlobalFocusChangeListener {
        void onGlobalFocusChanged(View old, View now);
    }

    public interface OnGlobalLayoutListener {
        void onGlobalLayout();
    }

    public interface OnPreDrawListener {
        boolean onPreDraw();
    }

    public interface OnDrawListener {
        void onDraw();
    }

    public interface OnTouchModeChangeListener {
        void onTouchModeChanged(boolean isInTouchMode);
    }

    public interface OnScrollChangedListener {
        void onScrollChanged();
    }

    /** All listeners of one window or of a view that is in no window yet. */
    private List<Object> listeners = new ArrayList<>();
    private boolean isAlive = true;

    ViewTreeObserver() {
    }

    void merge(ViewTreeObserver other) {
        listeners.addAll(other.listeners);
        other.isAlive = false;
        other.listeners = listeners;
    }

    void kill() {
        isAlive = false;
    }

    public boolean isAlive() {
        return isAlive;
    }

    private void add(Object listener) {
        if (!isAlive) {
            throw new IllegalStateException("This ViewTreeObserver is not alive, call getViewTreeObserver() again");
        }
        listeners.add(listener);
    }

    private <T> List<T> all(Class<T> kind) {
        List<T> result = new ArrayList<>();
        for (Object listener : listeners) {
            if (kind.isInstance(listener)) {
                result.add((T) listener);
            }
        }
        return result;
    }

    public void addOnWindowAttachListener(OnWindowAttachListener listener) {
        add(listener);
    }

    public void removeOnWindowAttachListener(OnWindowAttachListener listener) {
        listeners.remove(listener);
    }

    public void addOnWindowFocusChangeListener(OnWindowFocusChangeListener listener) {
        add(listener);
    }

    public void removeOnWindowFocusChangeListener(OnWindowFocusChangeListener listener) {
        listeners.remove(listener);
    }

    public void addOnGlobalFocusChangeListener(OnGlobalFocusChangeListener listener) {
        add(listener);
    }

    public void removeOnGlobalFocusChangeListener(OnGlobalFocusChangeListener listener) {
        listeners.remove(listener);
    }

    public void addOnGlobalLayoutListener(OnGlobalLayoutListener listener) {
        add(listener);
    }

    public void removeOnGlobalLayoutListener(OnGlobalLayoutListener listener) {
        listeners.remove(listener);
    }

    public void removeGlobalOnLayoutListener(OnGlobalLayoutListener listener) {
        listeners.remove(listener);
    }

    public void addOnPreDrawListener(OnPreDrawListener listener) {
        add(listener);
    }

    public void removeOnPreDrawListener(OnPreDrawListener listener) {
        listeners.remove(listener);
    }

    public void addOnDrawListener(OnDrawListener listener) {
        add(listener);
    }

    public void removeOnDrawListener(OnDrawListener listener) {
        listeners.remove(listener);
    }

    public void addOnTouchModeChangeListener(OnTouchModeChangeListener listener) {
        add(listener);
    }

    public void removeOnTouchModeChangeListener(OnTouchModeChangeListener listener) {
        listeners.remove(listener);
    }

    public void addOnScrollChangedListener(OnScrollChangedListener listener) {
        add(listener);
    }

    public void removeOnScrollChangedListener(OnScrollChangedListener listener) {
        listeners.remove(listener);
    }

    void tellAttached(boolean isAttached) {
        for (OnWindowAttachListener listener : all(OnWindowAttachListener.class)) {
            if (isAttached) {
                listener.onWindowAttached();
            } else {
                listener.onWindowDetached();
            }
        }
    }

    void tellWindowFocus(boolean hasFocus) {
        for (OnWindowFocusChangeListener listener : all(OnWindowFocusChangeListener.class)) {
            listener.onWindowFocusChanged(hasFocus);
        }
    }

    void tellFocus(View old, View now) {
        for (OnGlobalFocusChangeListener listener : all(OnGlobalFocusChangeListener.class)) {
            listener.onGlobalFocusChanged(old, now);
        }
    }

    void tellTouchMode(boolean isOn) {
        for (OnTouchModeChangeListener listener : all(OnTouchModeChangeListener.class)) {
            listener.onTouchModeChanged(isOn);
        }
    }

    void tellScrolled() {
        for (OnScrollChangedListener listener : all(OnScrollChangedListener.class)) {
            listener.onScrollChanged();
        }
    }

    public void dispatchOnGlobalLayout() {
        for (OnGlobalLayoutListener listener : all(OnGlobalLayoutListener.class)) {
            listener.onGlobalLayout();
        }
    }

    /** Returns whether someone wants to draw later instead. */
    public boolean dispatchOnPreDraw() {
        boolean waits = false;
        for (OnPreDrawListener listener : all(OnPreDrawListener.class)) {
            waits |= !listener.onPreDraw();
        }
        return waits;
    }

    public void dispatchOnDraw() {
        for (OnDrawListener listener : all(OnDrawListener.class)) {
            listener.onDraw();
        }
    }
}
