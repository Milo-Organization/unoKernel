package android.view.inputmethod;

import android.os.Bundle;
import android.os.Handler;
import android.view.KeyEvent;

public class InputConnectionWrapper implements InputConnection {
    private InputConnection target;

    public InputConnectionWrapper(InputConnection target, boolean isMutable) {
        this.target = target;
    }

    public void setTarget(InputConnection target) {
        this.target = target;
    }

    @Override
    public CharSequence getTextBeforeCursor(int count, int flags) {
        return target.getTextBeforeCursor(count, flags);
    }

    @Override
    public CharSequence getTextAfterCursor(int count, int flags) {
        return target.getTextAfterCursor(count, flags);
    }

    @Override
    public CharSequence getSelectedText(int flags) {
        return target.getSelectedText(flags);
    }

    @Override
    public int getCursorCapsMode(int modes) {
        return target.getCursorCapsMode(modes);
    }

    @Override
    public ExtractedText getExtractedText(ExtractedTextRequest request, int flags) {
        return target.getExtractedText(request, flags);
    }

    @Override
    public boolean deleteSurroundingText(int before, int after) {
        return target.deleteSurroundingText(before, after);
    }

    @Override
    public boolean deleteSurroundingTextInCodePoints(int before, int after) {
        return target.deleteSurroundingTextInCodePoints(before, after);
    }

    @Override
    public boolean setComposingText(CharSequence text, int cursor) {
        return target.setComposingText(text, cursor);
    }

    @Override
    public boolean setComposingRegion(int start, int end) {
        return target.setComposingRegion(start, end);
    }

    @Override
    public boolean finishComposingText() {
        return target.finishComposingText();
    }

    @Override
    public boolean commitText(CharSequence text, int cursor) {
        return target.commitText(text, cursor);
    }

    @Override
    public boolean commitCompletion(CompletionInfo text) {
        return target.commitCompletion(text);
    }

    @Override
    public boolean commitCorrection(CorrectionInfo correction) {
        return target.commitCorrection(correction);
    }

    @Override
    public boolean setSelection(int start, int end) {
        return target.setSelection(start, end);
    }

    @Override
    public boolean performEditorAction(int action) {
        return target.performEditorAction(action);
    }

    @Override
    public boolean performContextMenuAction(int id) {
        return target.performContextMenuAction(id);
    }

    @Override
    public boolean beginBatchEdit() {
        return target.beginBatchEdit();
    }

    @Override
    public boolean endBatchEdit() {
        return target.endBatchEdit();
    }

    @Override
    public boolean sendKeyEvent(KeyEvent event) {
        return target.sendKeyEvent(event);
    }

    @Override
    public boolean clearMetaKeyStates(int states) {
        return target.clearMetaKeyStates(states);
    }

    @Override
    public boolean reportFullscreenMode(boolean isOn) {
        return target.reportFullscreenMode(isOn);
    }

    @Override
    public boolean performPrivateCommand(String action, Bundle data) {
        return target.performPrivateCommand(action, data);
    }

    @Override
    public boolean requestCursorUpdates(int mode) {
        return target.requestCursorUpdates(mode);
    }

    @Override
    public Handler getHandler() {
        return target.getHandler();
    }

    @Override
    public void closeConnection() {
        target.closeConnection();
    }

    @Override
    public boolean commitContent(InputContentInfo info, int flags, Bundle options) {
        return target.commitContent(info, flags, options);
    }
}
