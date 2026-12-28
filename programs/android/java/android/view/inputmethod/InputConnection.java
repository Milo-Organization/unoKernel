package android.view.inputmethod;

import android.os.Bundle;
import android.os.Handler;
import android.view.KeyEvent;

public interface InputConnection {
    int GET_TEXT_WITH_STYLES = 1;
    int GET_EXTRACTED_TEXT_MONITOR = 1;
    int CURSOR_UPDATE_IMMEDIATE = 1;
    int CURSOR_UPDATE_MONITOR = 2;
    int INPUT_CONTENT_GRANT_READ_URI_PERMISSION = 1;

    CharSequence getTextBeforeCursor(int count, int flags);

    CharSequence getTextAfterCursor(int count, int flags);

    CharSequence getSelectedText(int flags);

    int getCursorCapsMode(int modes);

    ExtractedText getExtractedText(ExtractedTextRequest request, int flags);

    boolean deleteSurroundingText(int before, int after);

    boolean deleteSurroundingTextInCodePoints(int before, int after);

    boolean setComposingText(CharSequence text, int cursor);

    boolean setComposingRegion(int start, int end);

    boolean finishComposingText();

    boolean commitText(CharSequence text, int cursor);

    boolean commitCompletion(CompletionInfo text);

    boolean commitCorrection(CorrectionInfo correction);

    boolean setSelection(int start, int end);

    boolean performEditorAction(int action);

    boolean performContextMenuAction(int id);

    boolean beginBatchEdit();

    boolean endBatchEdit();

    boolean sendKeyEvent(KeyEvent event);

    boolean clearMetaKeyStates(int states);

    boolean reportFullscreenMode(boolean isOn);

    boolean performPrivateCommand(String action, Bundle data);

    boolean requestCursorUpdates(int mode);

    Handler getHandler();

    void closeConnection();

    boolean commitContent(InputContentInfo info, int flags, Bundle options);
}
