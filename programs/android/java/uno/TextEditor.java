package uno;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputType;
import android.text.Layout;
import android.text.Selection;
import android.text.Spannable;
import android.view.ContextMenu;
import android.view.KeyEvent;
import android.view.Menu;
import android.view.MotionEvent;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** Lets the user select and change the text of a view with the keyboard and the mouse. */
public final class TextEditor {
    private static final int BLINK = 530;
    private static final int MOST_STEPS = 100;

    /** How the text was before a change. */
    private static final class Step {
        final int start;
        final CharSequence before;
        final CharSequence after;
        final int cursor;

        Step(int start, CharSequence before, CharSequence after, int cursor) {
            this.start = start;
            this.before = before;
            this.after = after;
            this.cursor = cursor;
        }
    }

    private final TextView view;
    private final List<Step> done = new ArrayList<>();
    private final List<Step> undone = new ArrayList<>();
    private long shownSince;
    private float wantedX = -1;
    private int pressedAt = -1;
    private int clicks;
    private long lastClick;
    private boolean isSelecting;
    private final Runnable blink = this::blink;

    public TextEditor(TextView view) {
        this.view = view;
    }

    private Spannable text() {
        return (Spannable) view.getText();
    }

    private boolean canEdit() {
        return view.getKeyListener() != null && view.isEnabled() && view.getText() instanceof Editable;
    }

    private int start() {
        return Math.min(view.getSelectionStart(), view.getSelectionEnd());
    }

    private int end() {
        return Math.max(view.getSelectionStart(), view.getSelectionEnd());
    }

    // ---- The cursor ----

    /** Shows the cursor again after something happened to it. */
    public void awake() {
        shownSince = SystemClock.uptimeMillis();
        view.removeCallbacks(blink);
        view.postDelayed(blink, BLINK);
    }

    private void blink() {
        if (view.isFocused() && view.hasWindowFocus()) {
            view.invalidate();
            view.postDelayed(blink, BLINK);
        }
    }

    public void rest() {
        view.removeCallbacks(blink);
    }

    public boolean isCursorShown() {
        return canEdit() && view.isCursorVisible() && view.isFocused() && view.hasWindowFocus() && start() == end()
                && (SystemClock.uptimeMillis() - shownSince) / BLINK % 2 == 0;
    }

    private void move(int place, boolean keepsSelection) {
        int inside = Math.max(0, Math.min(place, view.length()));
        if (keepsSelection) {
            Selection.extendSelection(text(), inside);
        } else {
            Selection.setSelection(text(), inside);
        }
        wantedX = -1;
        moved();
    }

    private void moved() {
        awake();
        view.bringPointIntoView(view.getSelectionEnd());
        view.invalidate();
    }

    private static boolean isInWord(char letter) {
        return Character.isLetterOrDigit(letter) || letter == '_' || Character.isSurrogate(letter);
    }

    private int wordStart(int place) {
        CharSequence text = view.getText();
        int at = place;
        while (at > 0 && !isInWord(text.charAt(at - 1))) {
            at--;
        }
        while (at > 0 && isInWord(text.charAt(at - 1))) {
            at--;
        }
        return at;
    }

    private int wordEnd(int place) {
        CharSequence text = view.getText();
        int at = place;
        while (at < text.length() && !isInWord(text.charAt(at))) {
            at++;
        }
        while (at < text.length() && isInWord(text.charAt(at))) {
            at++;
        }
        return at;
    }

    private int before(int place) {
        CharSequence text = view.getText();
        return place <= 0 ? 0 : place > 1 && Character.isLowSurrogate(text.charAt(place - 1)) ? place - 2 : place - 1;
    }

    private int after(int place) {
        CharSequence text = view.getText();
        return place >= text.length() ? text.length() : Character.isHighSurrogate(text.charAt(place)) && place + 2
                <= text.length() ? place + 2 : place + 1;
    }

    /** Moves the cursor some lines up or down. False if there are no lines there. */
    private boolean moveLines(int count, boolean keepsSelection) {
        Layout layout = view.getLayout();
        if (layout == null) {
            return false;
        }
        int now = view.getSelectionEnd();
        int line = layout.getLineForOffset(now);
        int next = Math.max(0, Math.min(line + count, layout.getLineCount() - 1));
        if (next == line) {
            int edge = count < 0 ? 0 : view.length();
            if (edge == now) {
                return false;
            }
            move(edge, keepsSelection);
            return true;
        }
        float x = wantedX >= 0 ? wantedX : layout.getPrimaryHorizontal(now);
        move(layout.getOffsetForHorizontal(next, x), keepsSelection);
        wantedX = x;
        return true;
    }

    // ---- Changing the text ----

    private CharSequence allowed(CharSequence text) {
        CharSequence result = text;
        int type = view.getInputType();
        boolean isManyLines = (type & InputType.TYPE_TEXT_FLAG_MULTI_LINE) != 0 && (type & InputType.TYPE_MASK_CLASS)
                == InputType.TYPE_CLASS_TEXT;
        if (!isManyLines || view.isSingleLine()) {
            result = result.toString().replace('\n', ' ');
        }
        return result;
    }

    /** Puts a text where the selection is. */
    public void type(CharSequence typed) {
        if (!canEdit()) {
            return;
        }
        change(start(), end(), allowed(typed));
    }

    private void change(int start, int end, CharSequence now) {
        Editable text = (Editable) view.getText();
        CharSequence old = text.subSequence(start, end);
        int lengthBefore = text.length();
        int cursor = view.getSelectionEnd();
        text.replace(start, end, now);
        // Filters may have made it another text, and the app may have changed even more.
        int added = text.length() - lengthBefore + end - start;
        Editable all = (Editable) view.getText();
        if (all == text && added >= 0 && start + added <= text.length()) {
            CharSequence real = text.subSequence(start, start + added);
            if (old.length() > 0 || added > 0) {
                done.add(new Step(start, old, real, cursor));
                if (done.size() > MOST_STEPS) {
                    done.remove(0);
                }
                undone.clear();
            }
            if (view.getSelectionEnd() < 0 || start != end || added > 0) {
                int place = view.getSelectionEnd();
                boolean isMoved = place < start || place > start + added;
                if (isMoved || start() != end()) {
                    Selection.setSelection(text, start + added);
                }
            }
        }
        wantedX = -1;
        moved();
    }

    private boolean delete(int start, int end) {
        if (start < end) {
            change(start, end, "");
        }
        return true;
    }

    /** Forgets what could be undone, because the app has set another text. */
    public void forget() {
        done.clear();
        undone.clear();
    }

    private boolean step(List<Step> from, List<Step> to, boolean isBack) {
        if (from.isEmpty() || !canEdit()) {
            return false;
        }
        Step step = from.remove(from.size() - 1);
        Editable text = (Editable) view.getText();
        CharSequence now = isBack ? step.after : step.before;
        CharSequence next = isBack ? step.before : step.after;
        if (step.start + now.length() > text.length()) {
            forget();
            return false;
        }
        text.replace(step.start, step.start + now.length(), next);
        to.add(step);
        Selection.setSelection(text, isBack ? Math.min(step.cursor, text.length()) : step.start + next.length());
        moved();
        return true;
    }

    // ---- The clipboard and other things from the menu ----

    private ClipboardManager clipboard() {
        return (ClipboardManager) view.getContext().getSystemService(Context.CLIPBOARD_SERVICE);
    }

    private boolean isSecret() {
        return view.getTransformationMethod() instanceof android.text.method.PasswordTransformationMethod;
    }

    public boolean act(int what) {
        boolean hasSelection = start() != end();
        if (what == android.R.id.selectAll) {
            Selection.selectAll(text());
            view.invalidate();
        } else if (what == android.R.id.copy || what == android.R.id.cut) {
            if (hasSelection && !isSecret()) {
                clipboard().setPrimaryClip(ClipData.newPlainText(null, view.getText().subSequence(start(), end())));
                if (what == android.R.id.cut && canEdit()) {
                    delete(start(), end());
                }
            }
        } else if (what == android.R.id.paste || what == android.R.id.pasteAsPlainText) {
            ClipData clip = canEdit() ? clipboard().getPrimaryClip() : null;
            if (clip != null && clip.getItemCount() > 0) {
                CharSequence text = clip.getItemAt(0).coerceToText(view.getContext());
                if (text != null && text.length() > 0) {
                    type(text);
                }
            }
        } else if (what == android.R.id.undo) {
            return step(done, undone, true);
        } else if (what == android.R.id.redo) {
            return step(undone, done, false);
        } else {
            return false;
        }
        return true;
    }

    public void fill(ContextMenu menu) {
        boolean hasSelection = start() != end();
        if (canEdit() && hasSelection && !isSecret()) {
            menu.add(Menu.NONE, android.R.id.cut, 0, "Cut");
        }
        if (hasSelection && !isSecret()) {
            menu.add(Menu.NONE, android.R.id.copy, 1, "Copy");
        }
        if (canEdit()) {
            menu.add(Menu.NONE, android.R.id.paste, 2, "Paste");
        }
        if (view.length() > 0) {
            menu.add(Menu.NONE, android.R.id.selectAll, 3, "Select all");
        }
        for (int i = 0; i < menu.size(); i++) {
            menu.getItem(i).setOnMenuItemClickListener(item -> view.onTextContextMenuItem(item.getItemId()));
        }
    }

    public boolean shortcut(int code) {
        switch (code) {
            case KeyEvent.KEYCODE_A:
                return view.onTextContextMenuItem(android.R.id.selectAll);
            case KeyEvent.KEYCODE_C:
            case KeyEvent.KEYCODE_INSERT:
                return view.onTextContextMenuItem(android.R.id.copy);
            case KeyEvent.KEYCODE_X:
                return view.onTextContextMenuItem(android.R.id.cut);
            case KeyEvent.KEYCODE_V:
                return view.onTextContextMenuItem(android.R.id.paste);
            case KeyEvent.KEYCODE_Z:
                return view.onTextContextMenuItem(android.R.id.undo);
            case KeyEvent.KEYCODE_Y:
                return view.onTextContextMenuItem(android.R.id.redo);
            default:
                return false;
        }
    }

    // ---- Keys ----

    public boolean key(int code, KeyEvent event) {
        boolean keeps = event.isShiftPressed();
        boolean isWord = event.isCtrlPressed();
        int now = view.getSelectionEnd();
        Layout layout = view.getLayout();
        if (now < 0 || layout == null || event.isAltPressed() && event.getUnicodeChar() == 0) {
            return false;
        }
        boolean isRtl = layout.getParagraphDirection(layout.getLineForOffset(now)) == Layout.DIR_RIGHT_TO_LEFT;
        switch (code) {
            case KeyEvent.KEYCODE_DPAD_LEFT:
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                boolean isBack = code == KeyEvent.KEYCODE_DPAD_LEFT != isRtl;
                if (!keeps && start() != end()) {
                    move(isBack ? start() : end(), false);
                } else {
                    move(isBack ? isWord ? wordStart(now) : before(now) : isWord ? wordEnd(now) : after(now), keeps);
                }
                return true;
            case KeyEvent.KEYCODE_DPAD_UP:
                return moveLines(-1, keeps);
            case KeyEvent.KEYCODE_DPAD_DOWN:
                return moveLines(1, keeps);
            case KeyEvent.KEYCODE_PAGE_UP:
            case KeyEvent.KEYCODE_PAGE_DOWN:
                int page = Math.max(1, view.getHeight() / Math.max(1, view.getLineHeight()) - 1);
                return moveLines(code == KeyEvent.KEYCODE_PAGE_UP ? -page : page, keeps);
            case KeyEvent.KEYCODE_MOVE_HOME:
                move(isWord ? 0 : layout.getLineStart(layout.getLineForOffset(now)), keeps);
                return true;
            case KeyEvent.KEYCODE_MOVE_END:
                move(isWord ? view.length() : layout.getLineVisibleEnd(layout.getLineForOffset(now)), keeps);
                return true;
            default:
        }
        if (!canEdit()) {
            return false;
        }
        boolean hasSelection = start() != end();
        if (code == KeyEvent.KEYCODE_DEL) {
            return hasSelection ? delete(start(), end()) : delete(isWord ? wordStart(now) : before(now), now);
        }
        if (code == KeyEvent.KEYCODE_FORWARD_DEL) {
            return hasSelection ? delete(start(), end()) : delete(now, isWord ? wordEnd(now) : after(now));
        }
        if (code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER) {
            type("\n");
            return true;
        }
        int letter = event.getUnicodeChar();
        // The right Alt key and Control together write letters on some keyboards.
        boolean isShortcut = event.isCtrlPressed() && !event.isAltPressed() || event.isMetaPressed();
        if (letter >= 32 && letter != 127 && !isShortcut && !(letter >= 0xF700 && letter < 0xF900)) {
            type(capital(new String(Character.toChars(letter))));
            return true;
        }
        return false;
    }

    /** A field can want capital letters only. */
    private String capital(String letter) {
        int type = view.getInputType();
        boolean isText = (type & InputType.TYPE_MASK_CLASS) == InputType.TYPE_CLASS_TEXT;
        return isText && (type & InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS) != 0 ? letter.toUpperCase() : letter;
    }

    // ---- The mouse ----

    public boolean touch(MotionEvent event) {
        int place = view.getOffsetForPosition(event.getX(), event.getY());
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                clicks = event.getEventTime() - lastClick < 400 && Math.abs(place - pressedAt) < 3 ? clicks + 1 : 1;
                lastClick = event.getEventTime();
                pressedAt = place;
                isSelecting = true;
                if (clicks == 1 && (event.getMetaState() & KeyEvent.META_SHIFT_ON) != 0) {
                    move(place, true);
                    pressedAt = view.getSelectionStart();
                } else if (clicks == 2) {
                    int start = place < view.length() && isInWord(view.getText().charAt(place)) ? wordStart(place + 1)
                            : place;
                    int end = place < view.length() && isInWord(view.getText().charAt(place)) ? wordEnd(place) : place;
                    Selection.setSelection(text(), start, end);
                    moved();
                } else if (clicks > 2) {
                    Selection.selectAll(text());
                    view.invalidate();
                } else {
                    move(place, false);
                }
                return true;
            case MotionEvent.ACTION_MOVE:
                if (isSelecting && clicks == 1 && place != view.getSelectionEnd()) {
                    Selection.setSelection(text(), pressedAt, place);
                    moved();
                }
                return true;
            default:
                isSelecting = false;
                return true;
        }
    }

    public boolean isDragging() {
        return isSelecting && start() != end();
    }
}
