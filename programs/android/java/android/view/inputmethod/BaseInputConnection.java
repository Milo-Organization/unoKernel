package android.view.inputmethod;

import android.os.Bundle;
import android.os.Handler;
import android.text.Editable;
import android.text.Selection;
import android.view.KeyEvent;
import android.view.View;

public class BaseInputConnection implements InputConnection {
    private final View view;
    private Editable text;

    public BaseInputConnection(View view, boolean isFull) {
        this.view = view;
    }

    public Editable getEditable() {
        if (text == null) {
            text = Editable.Factory.getInstance().newEditable("");
            Selection.setSelection(text, 0);
        }
        return text;
    }

    private int start() {
        return Math.max(0, Math.min(Selection.getSelectionStart(getEditable()), Selection.getSelectionEnd(
                getEditable())));
    }

    private int end() {
        return Math.max(0, Math.max(Selection.getSelectionStart(getEditable()), Selection.getSelectionEnd(
                getEditable())));
    }

    @Override
    public CharSequence getTextBeforeCursor(int count, int flags) {
        return getEditable().subSequence(Math.max(0, start() - count), start()).toString();
    }

    @Override
    public CharSequence getTextAfterCursor(int count, int flags) {
        return getEditable().subSequence(end(), Math.min(getEditable().length(), end() + count)).toString();
    }

    @Override
    public CharSequence getSelectedText(int flags) {
        return start() == end() ? null : getEditable().subSequence(start(), end());
    }

    @Override
    public int getCursorCapsMode(int modes) {
        return 0;
    }

    @Override
    public ExtractedText getExtractedText(ExtractedTextRequest request, int flags) {
        return null;
    }

    @Override
    public boolean deleteSurroundingText(int before, int after) {
        int start = start();
        int end = end();
        getEditable().delete(end, Math.min(getEditable().length(), end + after));
        getEditable().delete(Math.max(0, start - before), start);
        return true;
    }

    @Override
    public boolean deleteSurroundingTextInCodePoints(int before, int after) {
        return deleteSurroundingText(before, after);
    }

    @Override
    public boolean setComposingText(CharSequence text, int cursor) {
        return commitText(text, cursor);
    }

    @Override
    public boolean setComposingRegion(int start, int end) {
        return true;
    }

    @Override
    public boolean finishComposingText() {
        return true;
    }

    @Override
    public boolean commitText(CharSequence text, int cursor) {
        int start = start();
        getEditable().replace(start, end(), text);
        Selection.setSelection(getEditable(), Math.min(getEditable().length(), start + text.length()));
        return true;
    }

    @Override
    public boolean commitCompletion(CompletionInfo text) {
        return false;
    }

    @Override
    public boolean commitCorrection(CorrectionInfo correction) {
        return false;
    }

    @Override
    public boolean setSelection(int start, int end) {
        int length = getEditable().length();
        if (start < 0 || end < 0 || start > length || end > length) {
            return true;
        }
        Selection.setSelection(getEditable(), start, end);
        return true;
    }

    @Override
    public boolean performEditorAction(int action) {
        return sendKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ENTER)) | sendKeyEvent(new KeyEvent(
                KeyEvent.ACTION_UP, KeyEvent.KEYCODE_ENTER));
    }

    @Override
    public boolean performContextMenuAction(int id) {
        return false;
    }

    @Override
    public boolean beginBatchEdit() {
        return false;
    }

    @Override
    public boolean endBatchEdit() {
        return false;
    }

    @Override
    public boolean sendKeyEvent(KeyEvent event) {
        view.dispatchKeyEvent(event);
        return false;
    }

    @Override
    public boolean clearMetaKeyStates(int states) {
        return true;
    }

    @Override
    public boolean reportFullscreenMode(boolean isOn) {
        return true;
    }

    @Override
    public boolean performPrivateCommand(String action, Bundle data) {
        return false;
    }

    @Override
    public boolean requestCursorUpdates(int mode) {
        return false;
    }

    @Override
    public Handler getHandler() {
        return null;
    }

    @Override
    public void closeConnection() {
    }

    @Override
    public boolean commitContent(InputContentInfo info, int flags, Bundle options) {
        return false;
    }
}
