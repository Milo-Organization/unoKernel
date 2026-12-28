package android.view.inputmethod;

import android.os.IBinder;
import android.os.ResultReceiver;
import android.view.View;

/** On a phone it shows and hides the keyboard on the screen. Here is a real one. */
public final class InputMethodManager {
    public static final int HIDE_IMPLICIT_ONLY = 1;
    public static final int HIDE_NOT_ALWAYS = 2;
    public static final int RESULT_HIDDEN = 3;
    public static final int RESULT_SHOWN = 2;
    public static final int RESULT_UNCHANGED_HIDDEN = 1;
    public static final int RESULT_UNCHANGED_SHOWN = 0;
    public static final int SHOW_FORCED = 2;
    public static final int SHOW_IMPLICIT = 1;

    private static View target() {
        View focused = uno.Stage.get().focused();
        return focused != null && focused.onCheckIsTextEditor() ? focused : null;
    }

    public boolean showSoftInput(View view, int flags) {
        return view.isFocused();
    }

    public boolean showSoftInput(View view, int flags, ResultReceiver result) {
        return view.isFocused();
    }

    public boolean hideSoftInputFromWindow(IBinder token, int flags) {
        return true;
    }

    public boolean hideSoftInputFromWindow(IBinder token, int flags, ResultReceiver result) {
        return true;
    }

    public void toggleSoftInput(int show, int hide) {
    }

    public void toggleSoftInputFromWindow(IBinder token, int show, int hide) {
    }

    public boolean isActive() {
        return target() != null;
    }

    public boolean isActive(View view) {
        return target() == view;
    }

    public boolean isAcceptingText() {
        return target() != null;
    }

    public boolean isFullscreenMode() {
        return false;
    }

    public void restartInput(View view) {
    }

    public void updateSelection(View view, int start, int end, int markedStart, int markedEnd) {
    }

    public void updateExtractedText(View view, int token, ExtractedText text) {
    }

    public void updateCursorAnchorInfo(View view, CursorAnchorInfo info) {
    }

    public void updateCursor(View view, int left, int top, int right, int bottom) {
    }

    public void displayCompletions(View view, CompletionInfo[] completions) {
    }

    public void showInputMethodPicker() {
    }

    public void dispatchKeyEventFromInputMethod(View view, android.view.KeyEvent event) {
        view.dispatchKeyEvent(event);
    }

    public java.util.List<InputMethodInfo> getInputMethodList() {
        return new java.util.ArrayList<>();
    }

    public java.util.List<InputMethodInfo> getEnabledInputMethodList() {
        return new java.util.ArrayList<>();
    }

    public InputMethodSubtype getCurrentInputMethodSubtype() {
        return null;
    }
}
