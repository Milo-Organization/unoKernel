package android.widget;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.TypedArray;
import android.graphics.BlendMode;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PorterDuff;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.os.LocaleList;
import android.os.Parcelable;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.Layout;
import android.text.Selection;
import android.text.SpanWatcher;
import android.text.Spannable;
import android.text.SpannableString;
import android.text.Spanned;
import android.text.StaticLayout;
import android.text.TextDirectionHeuristic;
import android.text.TextDirectionHeuristics;
import android.text.TextPaint;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.text.method.AllCapsTransformationMethod;
import android.text.method.ArrowKeyMovementMethod;
import android.text.method.DigitsKeyListener;
import android.text.method.KeyListener;
import android.text.method.LinkMovementMethod;
import android.text.method.MovementMethod;
import android.text.method.PasswordTransformationMethod;
import android.text.method.SingleLineTransformationMethod;
import android.text.method.TextKeyListener;
import android.text.method.TransformationMethod;
import android.text.style.UpdateAppearance;
import android.text.style.UpdateLayout;
import android.text.style.URLSpan;
import android.util.AttributeSet;
import android.util.TypedValue;
import android.view.ActionMode;
import android.view.ContextMenu;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import uno.SideDrawables;
import uno.TextEditor;

public class TextView extends View implements ViewTreeObserver.OnPreDrawListener {
    public static final int AUTO_SIZE_TEXT_TYPE_NONE = 0;
    public static final int AUTO_SIZE_TEXT_TYPE_UNIFORM = 1;
    public static final int FOCUSED_SEARCH_RESULT_INDEX_NONE = -1;
    private static final int[] ATTRIBUTES = {android.R.attr.textAppearance, android.R.attr.text,
        android.R.attr.hint, android.R.attr.textColor, android.R.attr.textColorHint,
        android.R.attr.textColorHighlight, android.R.attr.textColorLink, android.R.attr.textSize,
        android.R.attr.typeface, android.R.attr.textStyle, android.R.attr.fontFamily, android.R.attr.gravity,
        android.R.attr.maxWidth, android.R.attr.minWidth, android.R.attr.maxHeight, android.R.attr.minHeight,
        android.R.attr.width, android.R.attr.height, android.R.attr.lines, android.R.attr.maxLines,
        android.R.attr.minLines, android.R.attr.ems, android.R.attr.maxEms, android.R.attr.minEms,
        android.R.attr.singleLine, android.R.attr.ellipsize, android.R.attr.includeFontPadding,
        android.R.attr.inputType, android.R.attr.password, android.R.attr.digits, android.R.attr.numeric,
        android.R.attr.phoneNumber, android.R.attr.editable, android.R.attr.enabled, android.R.attr.maxLength,
        android.R.attr.drawableLeft, android.R.attr.drawableTop, android.R.attr.drawableRight,
        android.R.attr.drawableBottom, android.R.attr.drawableStart, android.R.attr.drawableEnd,
        android.R.attr.drawablePadding, android.R.attr.drawableTint, android.R.attr.lineSpacingExtra,
        android.R.attr.lineSpacingMultiplier, android.R.attr.lineHeight, android.R.attr.textAllCaps,
        android.R.attr.letterSpacing, android.R.attr.shadowColor, android.R.attr.shadowDx, android.R.attr.shadowDy,
        android.R.attr.shadowRadius, android.R.attr.autoLink, android.R.attr.linksClickable,
        android.R.attr.textIsSelectable, android.R.attr.cursorVisible, android.R.attr.selectAllOnFocus,
        android.R.attr.imeOptions, android.R.attr.imeActionLabel, android.R.attr.imeActionId,
        android.R.attr.scrollHorizontally, android.R.attr.textScaleX, android.R.attr.freezesText,
        android.R.attr.bufferType, android.R.attr.autoSizeTextType, android.R.attr.autoSizeMinTextSize,
        android.R.attr.autoSizeMaxTextSize, android.R.attr.autoSizeStepGranularity,
        android.R.attr.textFontWeight, android.R.attr.elegantTextHeight, android.R.attr.capitalize,
        android.R.attr.autoText, android.R.attr.textCursorDrawable, android.R.attr.privateImeOptions,
        android.R.attr.firstBaselineToTopHeight, android.R.attr.lastBaselineToBottomHeight};
    private static final int LINES = 0;
    private static final int PIXELS = 1;
    private static final int EMS = 2;

    public enum BufferType {
        NORMAL, SPANNABLE, EDITABLE
    }

    public interface OnEditorActionListener {
        boolean onEditorAction(TextView view, int action, KeyEvent event);
    }

    /** What stays when the screen is built anew. */
    public static class SavedState extends BaseSavedState {
        int start = -1;
        int end = -1;
        CharSequence text;

        SavedState(Parcelable above) {
            super(above);
        }

        @Override
        public String toString() {
            return "TextView.SavedState{start=" + start + " end=" + end + " text=" + text + "}";
        }
    }

    /** Hears what happens to the text itself. */
    private final class Changes implements TextWatcher, SpanWatcher {
        @Override
        public void beforeTextChanged(CharSequence text, int start, int count, int next) {
            for (TextWatcher each : watchers()) {
                each.beforeTextChanged(text, start, count, next);
            }
        }

        @Override
        public void onTextChanged(CharSequence text, int start, int before, int count) {
            changed();
            TextView.this.onTextChanged(text, start, before, count);
            for (TextWatcher each : watchers()) {
                each.onTextChanged(text, start, before, count);
            }
        }

        @Override
        public void afterTextChanged(Editable text) {
            for (TextWatcher each : watchers()) {
                each.afterTextChanged(text);
            }
        }

        private void span(Object span) {
            if (span == Selection.SELECTION_START || span == Selection.SELECTION_END) {
                invalidate();
                onSelectionChanged(getSelectionStart(), getSelectionEnd());
            } else if (span instanceof UpdateLayout || span instanceof android.text.style.ParagraphStyle) {
                changed();
            } else if (span instanceof UpdateAppearance || span instanceof android.text.style.CharacterStyle) {
                invalidate();
            }
        }

        @Override
        public void onSpanAdded(Spannable text, Object span, int start, int end) {
            span(span);
        }

        @Override
        public void onSpanRemoved(Spannable text, Object span, int start, int end) {
            span(span);
        }

        @Override
        public void onSpanChanged(Spannable text, Object span, int start, int end, int newStart, int newEnd) {
            span(span);
        }
    }

    private CharSequence text = "";
    private CharSequence shown = "";
    private CharSequence hint;
    private BufferType buffer = BufferType.NORMAL;
    private final TextPaint paint = new TextPaint(Paint.ANTI_ALIAS_FLAG);
    private final Paint behind = new Paint();
    private final Changes changes = new Changes();
    private final List<TextWatcher> watchers = new ArrayList<>();
    private Layout layout;
    private Layout hintLayout;
    private ColorStateList color = ColorStateList.valueOf(0xFF000000);
    private ColorStateList hintColor;
    private ColorStateList linkColor;
    private int nowColor;
    private int nowHintColor;
    private int highlight = 0x6633B5E5;
    private int gravity = Gravity.TOP | Gravity.START;
    private int most = Integer.MAX_VALUE;
    private int mostKind = LINES;
    private int least;
    private int leastKind = LINES;
    private int mostWide = Integer.MAX_VALUE;
    private int mostWideKind = PIXELS;
    private int leastWide;
    private int leastWideKind = PIXELS;
    private boolean isSingle;
    private boolean scrollsWide;
    private TextUtils.TruncateAt ellipsize;
    private float spacingMultiplier = 1;
    private float spacingAdd;
    private boolean withPadding = true;
    private TransformationMethod transformation;
    private MovementMethod movement;
    private KeyListener keys;
    private InputFilter[] filters = new InputFilter[0];
    private Editable.Factory editables = Editable.Factory.getInstance();
    private Spannable.Factory spannables = Spannable.Factory.getInstance();
    private SideDrawables sides;
    private ColorStateList sideTint;
    private PorterDuff.Mode sideTintMode;
    private TextEditor editor;
    private int inputType = InputType.TYPE_NULL;
    private int imeOptions;
    private CharSequence imeLabel;
    private int imeId;
    private String privateOptions;
    private Bundle inputExtras;
    private OnEditorActionListener onAction;
    private boolean isCursorVisible = true;
    private boolean selectsAll;
    private boolean isSelectable;
    private boolean linksClickable = true;
    private int autoLink;
    private boolean keepsText;
    private boolean isAllCaps;
    private CharSequence error;
    private Drawable errorBefore;
    private boolean hasError;
    private Drawable cursor;
    private int autoSize;
    private float autoLeast = 12;
    private float autoMost = 112;
    private float autoStep = 1;
    private int[] autoSizes;
    private int sizeUnit = TypedValue.COMPLEX_UNIT_PX;
    private boolean wasFocusedByTouch;
    private Locale locale;
    private Path selection;

    public TextView(Context context) {
        this(context, null);
    }

    public TextView(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.textViewStyle);
    }

    public TextView(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public TextView(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        paint.setTextSize(14);
        TypedArray values = context.obtainStyledAttributes(attributes, ATTRIBUTES, fromTheme, style);
        int appearance = values.getResourceId(0, 0);
        if (appearance != 0) {
            setTextAppearance(appearance);
        }
        read(values);
        values.recycle();
        refreshColors();
    }

    /** Reads everything that a layout or a style can say about a text. */
    private void read(TypedArray values) {
        CharSequence given = "";
        Typeface family = null;
        boolean hasFont = false;
        int textStyle = -1;
        int weight = -1;
        int numeric = 0;
        String digits = null;
        boolean isPassword = false;
        boolean isPhone = false;
        boolean isSingleSet = false;
        boolean isEditable = getDefaultEditable();
        int capitalize = -1;
        int length = -1;
        float shadowX = 0;
        float shadowY = 0;
        float shadowRadius = 0;
        int shadowColor = 0;
        Drawable[] drawables = new Drawable[6];
        boolean hasDrawables = false;
        float lineHeight = -1;
        int count = values.getIndexCount();
        for (int i = 0; i < count; i++) {
            int at = values.getIndex(i);
            switch (ATTRIBUTES[at]) {
                case android.R.attr.text:
                    given = values.getText(at);
                    break;
                case android.R.attr.hint:
                    hint = values.getText(at);
                    break;
                case android.R.attr.textColor:
                    color = orElse(values.getColorStateList(at), color);
                    break;
                case android.R.attr.textColorHint:
                    hintColor = values.getColorStateList(at);
                    break;
                case android.R.attr.textColorHighlight:
                    highlight = values.getColor(at, highlight);
                    break;
                case android.R.attr.textColorLink:
                    linkColor = values.getColorStateList(at);
                    break;
                case android.R.attr.textSize:
                    paint.setTextSize(values.getDimensionPixelSize(at, 14));
                    break;
                case android.R.attr.typeface:
                    family = new Typeface[] {null, Typeface.SANS_SERIF, Typeface.SERIF, Typeface.MONOSPACE}[values
                            .getInt(at, 0)];
                    hasFont = true;
                    break;
                case android.R.attr.fontFamily:
                    family = font(values, at);
                    hasFont = true;
                    break;
                case android.R.attr.textStyle:
                    textStyle = values.getInt(at, 0);
                    hasFont = true;
                    break;
                case android.R.attr.textFontWeight:
                    weight = values.getInt(at, -1);
                    hasFont = true;
                    break;
                case android.R.attr.gravity:
                    setGravity(values.getInt(at, gravity));
                    break;
                case android.R.attr.maxWidth:
                    setMaxWidth(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.minWidth:
                    setMinWidth(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.maxHeight:
                    setMaxHeight(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.minHeight:
                    setMinHeight(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.width:
                    setWidth(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.height:
                    setHeight(values.getDimensionPixelSize(at, -1));
                    break;
                case android.R.attr.lines:
                    setLines(values.getInt(at, -1));
                    break;
                case android.R.attr.maxLines:
                    setMaxLines(values.getInt(at, -1));
                    break;
                case android.R.attr.minLines:
                    setMinLines(values.getInt(at, -1));
                    break;
                case android.R.attr.ems:
                    setEms(values.getInt(at, -1));
                    break;
                case android.R.attr.maxEms:
                    setMaxEms(values.getInt(at, -1));
                    break;
                case android.R.attr.minEms:
                    setMinEms(values.getInt(at, -1));
                    break;
                case android.R.attr.singleLine:
                    isSingleSet = values.getBoolean(at, false);
                    break;
                case android.R.attr.ellipsize:
                    int where = values.getInt(at, 0);
                    ellipsize = where == 0 ? null : TextUtils.TruncateAt.values()[where - 1];
                    break;
                case android.R.attr.includeFontPadding:
                    withPadding = values.getBoolean(at, true);
                    break;
                case android.R.attr.inputType:
                    inputType = values.getInt(at, 0);
                    break;
                case android.R.attr.password:
                    isPassword = values.getBoolean(at, false);
                    break;
                case android.R.attr.digits:
                    digits = values.getString(at);
                    break;
                case android.R.attr.numeric:
                    numeric = values.getInt(at, 0);
                    break;
                case android.R.attr.phoneNumber:
                    isPhone = values.getBoolean(at, false);
                    break;
                case android.R.attr.editable:
                    isEditable = values.getBoolean(at, isEditable);
                    break;
                case android.R.attr.capitalize:
                    capitalize = values.getInt(at, -1);
                    break;
                case android.R.attr.enabled:
                    setEnabled(values.getBoolean(at, true));
                    break;
                case android.R.attr.maxLength:
                    length = values.getInt(at, -1);
                    break;
                case android.R.attr.drawableLeft:
                case android.R.attr.drawableTop:
                case android.R.attr.drawableRight:
                case android.R.attr.drawableBottom:
                    drawables[ATTRIBUTES[at] == android.R.attr.drawableLeft ? 0 : ATTRIBUTES[at]
                            == android.R.attr.drawableTop ? 1 : ATTRIBUTES[at] == android.R.attr.drawableRight ? 2
                            : 3] = values.getDrawable(at);
                    hasDrawables = true;
                    break;
                case android.R.attr.drawableStart:
                    drawables[4] = values.getDrawable(at);
                    hasDrawables = true;
                    break;
                case android.R.attr.drawableEnd:
                    drawables[5] = values.getDrawable(at);
                    hasDrawables = true;
                    break;
                case android.R.attr.drawablePadding:
                    setCompoundDrawablePadding(values.getDimensionPixelSize(at, 0));
                    break;
                case android.R.attr.drawableTint:
                    sideTint = values.getColorStateList(at);
                    break;
                case android.R.attr.lineSpacingExtra:
                    spacingAdd = values.getDimensionPixelSize(at, 0);
                    break;
                case android.R.attr.lineSpacingMultiplier:
                    spacingMultiplier = values.getFloat(at, 1);
                    break;
                case android.R.attr.lineHeight:
                    lineHeight = values.getDimensionPixelSize(at, -1);
                    break;
                case android.R.attr.textAllCaps:
                    isAllCaps = values.getBoolean(at, false);
                    break;
                case android.R.attr.letterSpacing:
                    paint.setLetterSpacing(values.getFloat(at, 0));
                    break;
                case android.R.attr.textScaleX:
                    paint.setTextScaleX(values.getFloat(at, 1));
                    break;
                case android.R.attr.shadowColor:
                    shadowColor = values.getInt(at, 0);
                    break;
                case android.R.attr.shadowDx:
                    shadowX = values.getFloat(at, 0);
                    break;
                case android.R.attr.shadowDy:
                    shadowY = values.getFloat(at, 0);
                    break;
                case android.R.attr.shadowRadius:
                    shadowRadius = values.getFloat(at, 0);
                    break;
                case android.R.attr.autoLink:
                    autoLink = values.getInt(at, 0);
                    break;
                case android.R.attr.linksClickable:
                    linksClickable = values.getBoolean(at, true);
                    break;
                case android.R.attr.textIsSelectable:
                    isSelectable = values.getBoolean(at, false);
                    break;
                case android.R.attr.cursorVisible:
                    isCursorVisible = values.getBoolean(at, true);
                    break;
                case android.R.attr.textCursorDrawable:
                    cursor = values.getDrawable(at);
                    break;
                case android.R.attr.selectAllOnFocus:
                    selectsAll = values.getBoolean(at, false);
                    break;
                case android.R.attr.imeOptions:
                    imeOptions = values.getInt(at, 0);
                    break;
                case android.R.attr.imeActionLabel:
                    imeLabel = values.getText(at);
                    break;
                case android.R.attr.imeActionId:
                    imeId = values.getInt(at, 0);
                    break;
                case android.R.attr.privateImeOptions:
                    privateOptions = values.getString(at);
                    break;
                case android.R.attr.scrollHorizontally:
                    scrollsWide = values.getBoolean(at, false);
                    break;
                case android.R.attr.freezesText:
                    keepsText = values.getBoolean(at, false);
                    break;
                case android.R.attr.bufferType:
                    buffer = BufferType.values()[values.getInt(at, 0)];
                    break;
                case android.R.attr.autoSizeTextType:
                    autoSize = values.getInt(at, 0);
                    break;
                case android.R.attr.autoSizeMinTextSize:
                    autoLeast = values.getDimension(at, autoLeast);
                    break;
                case android.R.attr.autoSizeMaxTextSize:
                    autoMost = values.getDimension(at, autoMost);
                    break;
                case android.R.attr.autoSizeStepGranularity:
                    autoStep = values.getDimension(at, autoStep);
                    break;
                default:
            }
        }
        if (hasFont) {
            Typeface now = paint.getTypeface();
            Typeface base = family != null ? family : now;
            int kind = textStyle >= 0 ? textStyle : now == null ? Typeface.NORMAL : now.getStyle();
            Typeface made = weight >= 0 ? Typeface.create(base, weight, (kind & Typeface.ITALIC) != 0) : family != null
                    && textStyle <= 0 ? family : Typeface.create(base, kind);
            setTypeface(made);
        }
        if (shadowColor != 0) {
            paint.setShadowLayer(shadowRadius, shadowX, shadowY, shadowColor);
        }
        if (hasDrawables) {
            boolean isRelative = drawables[4] != null || drawables[5] != null;
            if (isRelative) {
                setCompoundDrawablesRelativeWithIntrinsicBounds(drawables[4], drawables[1], drawables[5],
                        drawables[3]);
            } else {
                setCompoundDrawablesWithIntrinsicBounds(drawables[0], drawables[1], drawables[2], drawables[3]);
            }
        }
        if (isPassword) {
            inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
        } else if (isPhone) {
            inputType = InputType.TYPE_CLASS_PHONE;
        } else if (numeric != 0) {
            inputType = InputType.TYPE_CLASS_NUMBER | ((numeric & 2) != 0 ? InputType.TYPE_NUMBER_FLAG_SIGNED : 0)
                    | ((numeric & 4) != 0 ? InputType.TYPE_NUMBER_FLAG_DECIMAL : 0);
        } else if (isEditable && inputType == 0) {
            inputType = InputType.TYPE_CLASS_TEXT | (isSingleSet ? 0 : InputType.TYPE_TEXT_FLAG_MULTI_LINE)
                    | (capitalize > 0 ? InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS << (3 - capitalize) : 0);
        }
        if (inputType != 0 || digits != null) {
            keys = digits != null ? DigitsKeyListener.getInstance(digits) : keysFor(inputType);
            if (digits != null && inputType == 0) {
                inputType = InputType.TYPE_CLASS_TEXT;
            }
            buffer = BufferType.EDITABLE;
        }
        if (getDefaultMovementMethod() != null || keys != null || isSelectable) {
            movement = getDefaultMovementMethod() != null ? getDefaultMovementMethod() : ArrowKeyMovementMethod
                    .getInstance();
            editor = new TextEditor(this);
            focusLikeField();
        }
        if (isSelectable) {
            buffer = buffer == BufferType.NORMAL ? BufferType.SPANNABLE : buffer;
        }
        if (isSingleSet || keys != null && !isManyLines(inputType)) {
            isSingle = true;
            scrollsWide |= keys != null || ellipsize == null;
            setLines(1);
        }
        if (isPassword(inputType)) {
            transformation = PasswordTransformationMethod.getInstance();
            setTypeface(paint.getTypeface());
        } else if (isAllCaps) {
            transformation = new AllCapsTransformationMethod(getContext());
        } else if (isSingle) {
            transformation = SingleLineTransformationMethod.getInstance();
        }
        if (length >= 0) {
            filters = new InputFilter[] {new InputFilter.LengthFilter(length)};
        }
        if (lineHeight >= 0) {
            setLineHeight((int) lineHeight);
        }
        setText(given, buffer);
    }

    private void focusLikeField() {
        if (getFocusable() == FOCUSABLE_AUTO) {
            setFocusable(true);
            setFocusableInTouchMode(true);
            setClickable(true);
            setLongClickable(true);
        }
    }

    private static ColorStateList orElse(ColorStateList color, ColorStateList fallback) {
        return color == null ? fallback : color;
    }

    private static Typeface font(TypedArray values, int at) {
        if (values.getResourceId(at, 0) != 0) {
            try {
                Typeface found = values.getFont(at);
                if (found != null) {
                    return found;
                }
            } catch (RuntimeException error) {
                // It is a name then.
                return Typeface.create(values.getString(at), Typeface.NORMAL);
            }
        }
        return Typeface.create(values.getString(at), Typeface.NORMAL);
    }

    private static boolean isManyLines(int type) {
        return (type & (InputType.TYPE_MASK_CLASS | InputType.TYPE_TEXT_FLAG_MULTI_LINE)) == (InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
    }

    private static boolean isPassword(int type) {
        int kind = type & (InputType.TYPE_MASK_CLASS | InputType.TYPE_MASK_VARIATION);
        return kind == (InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD) || kind
                == (InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD) || kind
                == (InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
    }

    private static KeyListener keysFor(int type) {
        switch (type & InputType.TYPE_MASK_CLASS) {
            case InputType.TYPE_CLASS_NUMBER:
                return DigitsKeyListener.getInstance((type & InputType.TYPE_NUMBER_FLAG_SIGNED) != 0, (type
                        & InputType.TYPE_NUMBER_FLAG_DECIMAL) != 0);
            case InputType.TYPE_CLASS_PHONE:
                return DigitsKeyListener.getInstance("0123456789 +-().,;*#N/");
            case InputType.TYPE_CLASS_DATETIME:
                return DigitsKeyListener.getInstance("0123456789/-: apm");
            default:
                return type == InputType.TYPE_NULL ? null : TextKeyListener.getInstance();
        }
    }

    // ---- The text ----

    private List<TextWatcher> watchers() {
        return watchers.isEmpty() ? watchers : new ArrayList<>(watchers);
    }

    public CharSequence getText() {
        return text;
    }

    public int length() {
        return text.length();
    }

    public Editable getEditableText() {
        return text instanceof Editable ? (Editable) text : null;
    }

    public final void setText(CharSequence text) {
        setText(text, buffer);
    }

    public final void setTextKeepState(CharSequence text) {
        setTextKeepState(text, buffer);
    }

    public final void setTextKeepState(CharSequence text, BufferType type) {
        int start = getSelectionStart();
        int end = getSelectionEnd();
        setText(text, type);
        if (start >= 0 && end >= 0 && this.text instanceof Spannable) {
            int length = this.text.length();
            Selection.setSelection((Spannable) this.text, Math.min(start, length), Math.min(end, length));
        }
    }

    public final void setText(int id) {
        setText(getContext().getText(id));
    }

    public final void setText(int id, BufferType type) {
        setText(getContext().getText(id), type);
    }

    public final void setText(char[] letters, int start, int length) {
        setText(new String(letters, start, length));
    }

    public void setText(CharSequence given, BufferType type) {
        CharSequence next = given == null ? "" : given;
        for (InputFilter filter : filters) {
            CharSequence filtered = filter.filter(next, 0, next.length(), new SpannableString(""), 0, 0);
            next = filtered == null ? next : filtered;
        }
        CharSequence before = text;
        int oldLength = before.length();
        for (TextWatcher each : watchers()) {
            each.beforeTextChanged(before, 0, oldLength, next.length());
        }
        if (before instanceof Spannable) {
            ((Spannable) before).removeSpan(changes);
        }
        boolean isEditable = type == BufferType.EDITABLE || keys != null;
        if (isEditable) {
            Editable made = editables.newEditable(next);
            made.setFilters(filters);
            next = made;
        } else if (type == BufferType.SPANNABLE || movement != null) {
            next = spannables.newSpannable(next);
        } else {
            next = next instanceof Spanned ? new android.text.SpannedString(next) : next.toString();
        }
        if (autoLink != 0) {
            Spannable linked = next instanceof Spannable ? (Spannable) next : spannables.newSpannable(next);
            if (android.text.util.Linkify.addLinks(linked, autoLink)) {
                next = linked;
                if (linksClickable && movement == null) {
                    movement = LinkMovementMethod.getInstance();
                    focusLikeField();
                }
            }
        }
        buffer = isEditable ? BufferType.EDITABLE : type;
        text = next;
        if (next instanceof Spannable) {
            Spannable spannable = (Spannable) next;
            for (Changes old : spannable.getSpans(0, spannable.length(), Changes.class)) {
                spannable.removeSpan(old);
            }
            if (editor != null && Selection.getSelectionStart(spannable) < 0) {
                Selection.setSelection(spannable, 0);
            }
            spannable.setSpan(changes, 0, spannable.length(), Spanned.SPAN_INCLUSIVE_INCLUSIVE | 100
                    << Spanned.SPAN_PRIORITY_SHIFT);
        }
        if (editor != null) {
            editor.forget();
        }
        changed();
        onTextChanged(next, 0, oldLength, next.length());
        for (TextWatcher each : watchers()) {
            each.onTextChanged(next, 0, oldLength, next.length());
        }
        if (isEditable) {
            for (TextWatcher each : watchers()) {
                each.afterTextChanged((Editable) next);
            }
        }
    }

    public final void append(CharSequence more) {
        append(more, 0, more.length());
    }

    public void append(CharSequence more, int start, int end) {
        if (!(text instanceof Editable)) {
            setText(text, BufferType.EDITABLE);
        }
        ((Editable) text).append(more, start, end);
    }

    /** The text is another one, so it needs new lines. */
    private void changed() {
        CharSequence before = shown;
        shown = transformation == null ? text : transformation.getTransformation(text, this);
        if (shown == null) {
            shown = "";
        }
        int height = layout == null ? -1 : layout.getHeight();
        int width = layout == null ? -1 : layout.getWidth();
        layout = null;
        selection = null;
        if (hasError) {
            setError(null, null);
        }
        android.view.ViewGroup.LayoutParams params = getLayoutParams();
        // Often the size stays the same, and then nothing around it has to move.
        boolean isWidthFixed = params != null && params.width != android.view.ViewGroup.LayoutParams.WRAP_CONTENT;
        if (width >= 0 && isLaidOut() && isWidthFixed && autoSize == 0) {
            makeLayout(width);
            boolean isHeightFixed = params.height != android.view.ViewGroup.LayoutParams.WRAP_CONTENT;
            if ((isHeightFixed || layout.getHeight() == height) && before.length() > 0 == shown.length() > 0) {
                invalidate();
                return;
            }
        }
        if (editor == null || getWidth() == 0) {
            layout = null;
        }
        requestLayout();
        invalidate();
    }

    protected void onTextChanged(CharSequence text, int start, int before, int count) {
    }

    protected void onSelectionChanged(int start, int end) {
    }

    public void addTextChangedListener(TextWatcher watcher) {
        watchers.add(watcher);
    }

    public void removeTextChangedListener(TextWatcher watcher) {
        watchers.remove(watcher);
    }

    public final void setHint(CharSequence hint) {
        this.hint = hint;
        hintLayout = null;
        if (text.length() == 0) {
            requestLayout();
            invalidate();
        }
    }

    public final void setHint(int id) {
        setHint(getContext().getText(id));
    }

    public CharSequence getHint() {
        return hint;
    }

    public void setFilters(InputFilter[] filters) {
        if (filters == null) {
            throw new IllegalArgumentException();
        }
        this.filters = filters;
        if (text instanceof Editable) {
            ((Editable) text).setFilters(filters);
        }
    }

    public InputFilter[] getFilters() {
        return filters;
    }

    public final void setEditableFactory(Editable.Factory factory) {
        editables = factory;
        setText(text);
    }

    public final void setSpannableFactory(Spannable.Factory factory) {
        spannables = factory;
        setText(text);
    }

    public final TransformationMethod getTransformationMethod() {
        return transformation;
    }

    public final void setTransformationMethod(TransformationMethod method) {
        if (method != transformation) {
            transformation = method;
            isAllCaps = method instanceof AllCapsTransformationMethod;
            changed();
        }
    }

    public void setAllCaps(boolean isOn) {
        setTransformationMethod(isOn ? new AllCapsTransformationMethod(getContext()) : null);
    }

    public boolean isAllCaps() {
        return isAllCaps;
    }

    public URLSpan[] getUrls() {
        return text instanceof Spanned ? ((Spanned) text).getSpans(0, text.length(), URLSpan.class) : new URLSpan[0];
    }

    public final void setAutoLinkMask(int mask) {
        autoLink = mask;
    }

    public final int getAutoLinkMask() {
        return autoLink;
    }

    public final void setLinksClickable(boolean isOn) {
        linksClickable = isOn;
    }

    public final boolean getLinksClickable() {
        return linksClickable;
    }

    @Override
    public void findViewsWithText(ArrayList<View> result, CharSequence searched, int flags) {
        super.findViewsWithText(result, searched, flags);
        if (!result.contains(this) && (flags & FIND_VIEWS_WITH_TEXT) != 0 && text.toString().toLowerCase().contains(
                searched.toString().toLowerCase())) {
            result.add(this);
        }
    }

    // ---- How it looks ----

    public TextPaint getPaint() {
        return paint;
    }

    public int getPaintFlags() {
        return paint.getFlags();
    }

    public void setPaintFlags(int flags) {
        if (paint.getFlags() != flags) {
            paint.setFlags(flags);
            measureAgain();
        }
    }

    private void measureAgain() {
        layout = null;
        hintLayout = null;
        selection = null;
        requestLayout();
        invalidate();
    }

    @Deprecated
    public void setTextAppearance(Context context, int style) {
        TypedArray values = context.obtainStyledAttributes(style, new int[] {android.R.attr.textColor,
            android.R.attr.textColorHint, android.R.attr.textColorHighlight, android.R.attr.textColorLink,
            android.R.attr.textSize, android.R.attr.fontFamily, android.R.attr.textStyle,
            android.R.attr.textAllCaps, android.R.attr.letterSpacing, android.R.attr.typeface});
        color = orElse(values.getColorStateList(0), color);
        hintColor = orElse(values.getColorStateList(1), hintColor);
        highlight = values.getColor(2, highlight);
        linkColor = orElse(values.getColorStateList(3), linkColor);
        if (values.hasValue(4)) {
            paint.setTextSize(values.getDimensionPixelSize(4, 14));
        }
        if (values.hasValue(5) || values.hasValue(6) || values.hasValue(9)) {
            Typeface family = values.hasValue(5) ? font(values, 5) : values.getInt(9, 0) == 3 ? Typeface.MONOSPACE
                    : null;
            int kind = values.getInt(6, 0);
            setTypeface(kind == 0 && family != null ? family : Typeface.create(family, kind));
        }
        if (values.getBoolean(7, false)) {
            setAllCaps(true);
        }
        if (values.hasValue(8)) {
            paint.setLetterSpacing(values.getFloat(8, 0));
        }
        values.recycle();
        refreshColors();
        measureAgain();
    }

    public void setTextAppearance(int style) {
        setTextAppearance(getContext(), style);
    }

    public void setTextColor(int color) {
        setTextColor(ColorStateList.valueOf(color));
    }

    public void setTextColor(ColorStateList color) {
        if (color == null) {
            throw new NullPointerException();
        }
        this.color = color;
        refreshColors();
    }

    public final ColorStateList getTextColors() {
        return color;
    }

    public final int getCurrentTextColor() {
        return nowColor;
    }

    public final void setHintTextColor(int color) {
        setHintTextColor(ColorStateList.valueOf(color));
    }

    public final void setHintTextColor(ColorStateList color) {
        hintColor = color;
        refreshColors();
    }

    public final ColorStateList getHintTextColors() {
        return hintColor;
    }

    public final int getCurrentHintTextColor() {
        return hintColor == null ? nowColor : nowHintColor;
    }

    public final void setLinkTextColor(int color) {
        setLinkTextColor(ColorStateList.valueOf(color));
    }

    public final void setLinkTextColor(ColorStateList color) {
        linkColor = color;
        refreshColors();
    }

    public final ColorStateList getLinkTextColors() {
        return linkColor;
    }

    public void setHighlightColor(int color) {
        highlight = color;
        invalidate();
    }

    public int getHighlightColor() {
        return highlight;
    }

    private void refreshColors() {
        int[] state = getDrawableState();
        int next = color.getColorForState(state, 0);
        int nextHint = hintColor == null ? next & 0xFFFFFF | 0x80000000 : hintColor.getColorForState(state, 0);
        if (linkColor != null) {
            paint.linkColor = linkColor.getColorForState(state, 0);
        }
        if (next != nowColor || nextHint != nowHintColor) {
            nowColor = next;
            nowHintColor = nextHint;
            invalidate();
        }
    }

    public void setShadowLayer(float radius, float x, float y, int color) {
        paint.setShadowLayer(radius, x, y, color);
        invalidate();
    }

    public float getTextSize() {
        return paint.getTextSize();
    }

    public int getTextSizeUnit() {
        return sizeUnit;
    }

    public void setTextSize(float size) {
        setTextSize(TypedValue.COMPLEX_UNIT_SP, size);
    }

    public void setTextSize(int unit, float size) {
        sizeUnit = unit;
        if (autoSize == 0) {
            float pixels = TypedValue.applyDimension(unit, size, getResources().getDisplayMetrics());
            if (pixels != paint.getTextSize()) {
                paint.setTextSize(pixels);
                measureAgain();
            }
        }
    }

    public float getTextScaleX() {
        return paint.getTextScaleX();
    }

    public void setTextScaleX(float scale) {
        paint.setTextScaleX(scale);
        measureAgain();
    }

    public Typeface getTypeface() {
        return paint.getTypeface();
    }

    public void setTypeface(Typeface font) {
        if (paint.getTypeface() != font) {
            paint.setTypeface(font);
            measureAgain();
        }
    }

    public void setTypeface(Typeface font, int style) {
        if (style > 0) {
            setTypeface(Typeface.create(font, style));
        } else {
            paint.setFakeBoldText(false);
            paint.setTextSkewX(0);
            setTypeface(font);
        }
    }

    public float getLetterSpacing() {
        return paint.getLetterSpacing();
    }

    public void setLetterSpacing(float spacing) {
        if (paint.getLetterSpacing() != spacing) {
            paint.setLetterSpacing(spacing);
            measureAgain();
        }
    }

    public void setFontFeatureSettings(String settings) {
    }

    public String getFontFeatureSettings() {
        return null;
    }

    public boolean setFontVariationSettings(String settings) {
        return false;
    }

    public String getFontVariationSettings() {
        return null;
    }

    public void setElegantTextHeight(boolean isOn) {
    }

    public boolean isElegantTextHeight() {
        return false;
    }

    public void setFallbackLineSpacing(boolean isOn) {
    }

    public boolean isFallbackLineSpacing() {
        return true;
    }

    public void setBreakStrategy(int strategy) {
    }

    public int getBreakStrategy() {
        return 0;
    }

    public void setHyphenationFrequency(int frequency) {
    }

    public int getHyphenationFrequency() {
        return 0;
    }

    public void setJustificationMode(int mode) {
    }

    public int getJustificationMode() {
        return 0;
    }

    public void setLineBreakStyle(int style) {
    }

    public void setLineBreakWordStyle(int style) {
    }

    public void setTextLocale(Locale locale) {
        this.locale = locale;
    }

    public Locale getTextLocale() {
        return locale == null ? Locale.getDefault() : locale;
    }

    public void setTextLocales(LocaleList locales) {
        locale = locales.isEmpty() ? null : locales.get(0);
    }

    public LocaleList getTextLocales() {
        return new LocaleList(getTextLocale());
    }

    // ---- Pictures next to the text ----

    private SideDrawables sides() {
        if (sides == null) {
            sides = new SideDrawables();
        }
        return sides;
    }

    private void side(int place, Drawable drawable) {
        Drawable old = sides().all[place];
        if (old != null && old != drawable) {
            old.setCallback(null);
        }
        sides.all[place] = drawable;
        if (drawable != null) {
            drawable.setCallback(this);
            if (sideTint != null) {
                drawable.mutate().setTintList(sideTint);
                if (sideTintMode != null) {
                    drawable.setTintMode(sideTintMode);
                }
            }
            if (drawable.isStateful()) {
                drawable.setState(getDrawableState());
            }
        }
    }

    public void setCompoundDrawables(Drawable left, Drawable top, Drawable right, Drawable bottom) {
        if (sides == null && left == null && top == null && right == null && bottom == null) {
            return;
        }
        side(0, left);
        side(1, top);
        side(2, right);
        side(3, bottom);
        sides.relative[0] = null;
        sides.relative[1] = null;
        measureAgain();
    }

    private static Drawable whole(Drawable drawable) {
        if (drawable != null) {
            drawable.setBounds(0, 0, Math.max(0, drawable.getIntrinsicWidth()), Math.max(0, drawable
                    .getIntrinsicHeight()));
        }
        return drawable;
    }

    private Drawable load(int id) {
        return id == 0 ? null : getContext().getDrawable(id);
    }

    public void setCompoundDrawablesWithIntrinsicBounds(Drawable left, Drawable top, Drawable right,
            Drawable bottom) {
        setCompoundDrawables(whole(left), whole(top), whole(right), whole(bottom));
    }

    public void setCompoundDrawablesWithIntrinsicBounds(int left, int top, int right, int bottom) {
        setCompoundDrawablesWithIntrinsicBounds(load(left), load(top), load(right), load(bottom));
    }

    public void setCompoundDrawablesRelative(Drawable start, Drawable top, Drawable end, Drawable bottom) {
        boolean isRtl = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        setCompoundDrawables(isRtl ? end : start, top, isRtl ? start : end, bottom);
        if (sides != null) {
            sides.relative[0] = start;
            sides.relative[1] = end;
        }
    }

    public void setCompoundDrawablesRelativeWithIntrinsicBounds(Drawable start, Drawable top, Drawable end,
            Drawable bottom) {
        setCompoundDrawablesRelative(whole(start), whole(top), whole(end), whole(bottom));
    }

    public void setCompoundDrawablesRelativeWithIntrinsicBounds(int start, int top, int end, int bottom) {
        setCompoundDrawablesRelativeWithIntrinsicBounds(load(start), load(top), load(end), load(bottom));
    }

    @Override
    public void onRtlPropertiesChanged(int direction) {
        super.onRtlPropertiesChanged(direction);
        if (sides != null && (sides.relative[0] != null || sides.relative[1] != null)) {
            boolean isRtl = direction == LAYOUT_DIRECTION_RTL;
            side(0, sides.relative[isRtl ? 1 : 0]);
            side(2, sides.relative[isRtl ? 0 : 1]);
        }
    }

    public Drawable[] getCompoundDrawables() {
        return sides == null ? new Drawable[4] : sides.all.clone();
    }

    public Drawable[] getCompoundDrawablesRelative() {
        Drawable[] result = getCompoundDrawables();
        if (getLayoutDirection() == LAYOUT_DIRECTION_RTL) {
            Drawable left = result[0];
            result[0] = result[2];
            result[2] = left;
        }
        return result;
    }

    public void setCompoundDrawablePadding(int space) {
        sides().space = space;
        measureAgain();
    }

    public int getCompoundDrawablePadding() {
        return sides == null ? 0 : sides.space;
    }

    public void setCompoundDrawableTintList(ColorStateList tint) {
        sideTint = tint;
        for (int i = 0; sides != null && i < 4; i++) {
            side(i, sides.all[i]);
        }
        invalidate();
    }

    public ColorStateList getCompoundDrawableTintList() {
        return sideTint;
    }

    public void setCompoundDrawableTintMode(PorterDuff.Mode mode) {
        sideTintMode = mode;
        setCompoundDrawableTintList(sideTint);
    }

    public PorterDuff.Mode getCompoundDrawableTintMode() {
        return sideTintMode;
    }

    public void setCompoundDrawableTintBlendMode(BlendMode mode) {
    }

    @Override
    protected boolean verifyDrawable(Drawable drawable) {
        if (sides != null) {
            for (Drawable each : sides.all) {
                if (each == drawable && drawable != null) {
                    return true;
                }
            }
        }
        return super.verifyDrawable(drawable);
    }

    @Override
    public void invalidateDrawable(Drawable drawable) {
        if (verifyDrawable(drawable)) {
            invalidate();
        }
    }

    @Override
    protected void drawableStateChanged() {
        super.drawableStateChanged();
        if (color == null) {
            return;
        }
        refreshColors();
        if (sides != null) {
            for (Drawable each : sides.all) {
                if (each != null && each.isStateful() && each.setState(getDrawableState())) {
                    invalidate();
                }
            }
        }
    }

    @Override
    public void jumpDrawablesToCurrentState() {
        super.jumpDrawablesToCurrentState();
        if (sides != null) {
            for (Drawable each : sides.all) {
                if (each != null) {
                    each.jumpToCurrentState();
                }
            }
        }
    }

    // ---- Room around the text ----

    public int getCompoundPaddingLeft() {
        return getPaddingLeft() + (sides == null ? 0 : sides.room(0));
    }

    public int getCompoundPaddingTop() {
        return getPaddingTop() + (sides == null ? 0 : sides.room(1));
    }

    public int getCompoundPaddingRight() {
        return getPaddingRight() + (sides == null ? 0 : sides.room(2));
    }

    public int getCompoundPaddingBottom() {
        return getPaddingBottom() + (sides == null ? 0 : sides.room(3));
    }

    public int getCompoundPaddingStart() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getCompoundPaddingRight() : getCompoundPaddingLeft();
    }

    public int getCompoundPaddingEnd() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getCompoundPaddingLeft() : getCompoundPaddingRight();
    }

    public int getExtendedPaddingTop() {
        return getCompoundPaddingTop();
    }

    public int getExtendedPaddingBottom() {
        return getCompoundPaddingBottom();
    }

    public int getTotalPaddingLeft() {
        return getCompoundPaddingLeft();
    }

    public int getTotalPaddingRight() {
        return getCompoundPaddingRight();
    }

    public int getTotalPaddingStart() {
        return getCompoundPaddingStart();
    }

    public int getTotalPaddingEnd() {
        return getCompoundPaddingEnd();
    }

    public int getTotalPaddingTop() {
        return getExtendedPaddingTop() + down();
    }

    public int getTotalPaddingBottom() {
        return getExtendedPaddingBottom();
    }

    @Override
    public void setPadding(int left, int top, int right, int bottom) {
        if (left != getPaddingLeft() || top != getPaddingTop() || right != getPaddingRight() || bottom
                != getPaddingBottom()) {
            layout = null;
            hintLayout = null;
        }
        super.setPadding(left, top, right, bottom);
    }

    @Override
    public void setPaddingRelative(int start, int top, int end, int bottom) {
        layout = null;
        hintLayout = null;
        super.setPaddingRelative(start, top, end, bottom);
    }

    public void setGravity(int wanted) {
        int next = wanted;
        if ((next & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK) == 0) {
            next |= Gravity.START;
        }
        if ((next & Gravity.VERTICAL_GRAVITY_MASK) == 0) {
            next |= Gravity.TOP;
        }
        if (next != gravity) {
            gravity = next;
            layout = null;
            hintLayout = null;
            if (isLaidOut()) {
                requestLayout();
            }
            invalidate();
        }
    }

    public int getGravity() {
        return gravity;
    }

    // ---- Size ----

    public void setMaxLines(int count) {
        most = count;
        mostKind = LINES;
        measureAgain();
    }

    public int getMaxLines() {
        return mostKind == LINES ? most : -1;
    }

    public void setMinLines(int count) {
        least = count;
        leastKind = LINES;
        measureAgain();
    }

    public int getMinLines() {
        return leastKind == LINES ? least : -1;
    }

    public void setLines(int count) {
        setMaxLines(count);
        setMinLines(count);
    }

    public void setMaxHeight(int height) {
        most = height;
        mostKind = PIXELS;
        measureAgain();
    }

    public int getMaxHeight() {
        return mostKind == PIXELS ? most : -1;
    }

    public void setMinHeight(int height) {
        least = height;
        leastKind = PIXELS;
        measureAgain();
    }

    public int getMinHeight() {
        return leastKind == PIXELS ? least : -1;
    }

    public void setHeight(int height) {
        setMaxHeight(height);
        setMinHeight(height);
    }

    public void setMaxEms(int count) {
        mostWide = count;
        mostWideKind = EMS;
        measureAgain();
    }

    public int getMaxEms() {
        return mostWideKind == EMS ? mostWide : -1;
    }

    public void setMinEms(int count) {
        leastWide = count;
        leastWideKind = EMS;
        measureAgain();
    }

    public int getMinEms() {
        return leastWideKind == EMS ? leastWide : -1;
    }

    public void setEms(int count) {
        setMaxEms(count);
        setMinEms(count);
    }

    public void setMaxWidth(int width) {
        mostWide = width;
        mostWideKind = PIXELS;
        measureAgain();
    }

    public int getMaxWidth() {
        return mostWideKind == PIXELS ? mostWide : -1;
    }

    public void setMinWidth(int width) {
        leastWide = width;
        leastWideKind = PIXELS;
        measureAgain();
    }

    public int getMinWidth() {
        return leastWideKind == PIXELS ? leastWide : -1;
    }

    public void setWidth(int width) {
        setMaxWidth(width);
        setMinWidth(width);
    }

    public void setSingleLine() {
        setSingleLine(true);
    }

    public void setSingleLine(boolean isOn) {
        isSingle = isOn;
        if (keys != null && (inputType & InputType.TYPE_MASK_CLASS) == InputType.TYPE_CLASS_TEXT) {
            inputType = isOn ? inputType & ~InputType.TYPE_TEXT_FLAG_MULTI_LINE : inputType
                    | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
        }
        scrollsWide = isOn && (ellipsize == null || keys != null);
        if (isOn) {
            setLines(1);
            if (transformation == null) {
                setTransformationMethod(SingleLineTransformationMethod.getInstance());
            }
        } else {
            setMaxLines(Integer.MAX_VALUE);
            setMinLines(0);
            if (transformation instanceof SingleLineTransformationMethod) {
                setTransformationMethod(null);
            }
        }
    }

    public boolean isSingleLine() {
        return isSingle;
    }

    public void setEllipsize(TextUtils.TruncateAt where) {
        if (ellipsize != where) {
            ellipsize = where;
            if (isSingle && keys == null) {
                scrollsWide = where == null;
            }
            measureAgain();
        }
    }

    public TextUtils.TruncateAt getEllipsize() {
        return ellipsize;
    }

    public void setMarqueeRepeatLimit(int count) {
    }

    public int getMarqueeRepeatLimit() {
        return 0;
    }

    public void setHorizontallyScrolling(boolean isOn) {
        if (scrollsWide != isOn) {
            scrollsWide = isOn;
            measureAgain();
        }
    }

    public final boolean isHorizontallyScrollable() {
        return scrollsWide;
    }

    public void setIncludeFontPadding(boolean isOn) {
        withPadding = isOn;
    }

    public boolean getIncludeFontPadding() {
        return withPadding;
    }

    public void setLineSpacing(float add, float multiplier) {
        if (spacingAdd != add || spacingMultiplier != multiplier) {
            spacingAdd = add;
            spacingMultiplier = multiplier;
            measureAgain();
        }
    }

    public float getLineSpacingExtra() {
        return spacingAdd;
    }

    public float getLineSpacingMultiplier() {
        return spacingMultiplier;
    }

    public int getLineHeight() {
        return Math.round(paint.getFontMetricsInt(null) * spacingMultiplier + spacingAdd);
    }

    public void setLineHeight(int height) {
        setLineSpacing(height - paint.getFontMetricsInt(null), 1);
    }

    public void setLineHeight(int unit, float height) {
        setLineHeight(Math.round(TypedValue.applyDimension(unit, height, getResources().getDisplayMetrics())));
    }

    public void setFirstBaselineToTopHeight(int height) {
        Paint.FontMetricsInt metrics = paint.getFontMetricsInt();
        setPadding(getPaddingLeft(), Math.max(0, height + metrics.top), getPaddingRight(), getPaddingBottom());
    }

    public void setLastBaselineToBottomHeight(int height) {
        Paint.FontMetricsInt metrics = paint.getFontMetricsInt();
        setPadding(getPaddingLeft(), getPaddingTop(), getPaddingRight(), Math.max(0, height - metrics.bottom));
    }

    public int getFirstBaselineToTopHeight() {
        return getPaddingTop() - paint.getFontMetricsInt().top;
    }

    public int getLastBaselineToBottomHeight() {
        return getPaddingBottom() + paint.getFontMetricsInt().bottom;
    }

    // ---- A size of the letters that fits ----

    public void setAutoSizeTextTypeWithDefaults(int type) {
        autoSize = type;
        autoSizes = null;
        measureAgain();
    }

    public void setAutoSizeTextTypeUniformWithConfiguration(int least, int most, int step, int unit) {
        android.util.DisplayMetrics metrics = getResources().getDisplayMetrics();
        autoLeast = TypedValue.applyDimension(unit, least, metrics);
        autoMost = TypedValue.applyDimension(unit, most, metrics);
        autoStep = TypedValue.applyDimension(unit, step, metrics);
        setAutoSizeTextTypeWithDefaults(AUTO_SIZE_TEXT_TYPE_UNIFORM);
    }

    public void setAutoSizeTextTypeUniformWithPresetSizes(int[] sizes, int unit) {
        setAutoSizeTextTypeWithDefaults(AUTO_SIZE_TEXT_TYPE_UNIFORM);
        autoSizes = new int[sizes.length];
        for (int i = 0; i < sizes.length; i++) {
            autoSizes[i] = Math.round(TypedValue.applyDimension(unit, sizes[i], getResources().getDisplayMetrics()));
        }
        java.util.Arrays.sort(autoSizes);
    }

    public int getAutoSizeTextType() {
        return autoSize;
    }

    public int getAutoSizeStepGranularity() {
        return Math.round(autoStep);
    }

    public int getAutoSizeMinTextSize() {
        return Math.round(autoLeast);
    }

    public int getAutoSizeMaxTextSize() {
        return Math.round(autoMost);
    }

    public int[] getAutoSizeTextAvailableSizes() {
        return autoSizes == null ? new int[0] : autoSizes;
    }

    private void fitSize(int width, int height) {
        if (width <= 0 || height <= 0) {
            return;
        }
        int count = autoSizes != null ? autoSizes.length : (int) ((autoMost - autoLeast) / Math.max(0.5f, autoStep))
                + 1;
        int low = 0;
        int high = count - 1;
        while (low < high) {
            int middle = (low + high + 1) / 2;
            paint.setTextSize(autoSizes != null ? autoSizes[middle] : autoLeast + middle * autoStep);
            Layout made = make(shown, isSingle ? 1 << 20 : width, null);
            boolean fits = made.getHeight() <= height && (!isSingle || made.getLineWidth(0) <= width) && (mostKind
                    != LINES || made.getLineCount() <= most);
            if (fits) {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        paint.setTextSize(autoSizes != null ? autoSizes[low] : autoLeast + low * autoStep);
    }

    // ---- Lines ----

    private Layout.Alignment alignment() {
        switch (getTextAlignment()) {
            case TEXT_ALIGNMENT_CENTER:
                return Layout.Alignment.ALIGN_CENTER;
            case TEXT_ALIGNMENT_TEXT_END:
            case TEXT_ALIGNMENT_VIEW_END:
                return Layout.Alignment.ALIGN_OPPOSITE;
            case TEXT_ALIGNMENT_TEXT_START:
            case TEXT_ALIGNMENT_VIEW_START:
                return Layout.Alignment.ALIGN_NORMAL;
            default:
        }
        int side = gravity & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK;
        if (side == Gravity.CENTER_HORIZONTAL) {
            return Layout.Alignment.ALIGN_CENTER;
        }
        if (side == Gravity.LEFT || side == Gravity.RIGHT) {
            boolean isBack = direction().isRtl(shown, 0, shown.length());
            return side == Gravity.LEFT != isBack ? Layout.Alignment.ALIGN_NORMAL : Layout.Alignment.ALIGN_OPPOSITE;
        }
        return side == Gravity.END ? Layout.Alignment.ALIGN_OPPOSITE : Layout.Alignment.ALIGN_NORMAL;
    }

    private TextDirectionHeuristic direction() {
        if (transformation instanceof PasswordTransformationMethod) {
            return TextDirectionHeuristics.LTR;
        }
        switch (getTextDirection()) {
            case TEXT_DIRECTION_LTR:
                return TextDirectionHeuristics.LTR;
            case TEXT_DIRECTION_RTL:
                return TextDirectionHeuristics.RTL;
            case TEXT_DIRECTION_ANY_RTL:
                return TextDirectionHeuristics.ANYRTL_LTR;
            default:
                return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? TextDirectionHeuristics.FIRSTSTRONG_RTL
                        : TextDirectionHeuristics.FIRSTSTRONG_LTR;
        }
    }

    private Layout make(CharSequence what, int width, TextUtils.TruncateAt where) {
        TextUtils.TruncateAt dots = where == TextUtils.TruncateAt.MARQUEE ? TextUtils.TruncateAt.END : where;
        StaticLayout.Builder builder = StaticLayout.Builder.obtain(what, 0, what.length(), paint, Math.max(0, width));
        builder.setAlignment(alignment()).setLineSpacing(spacingAdd, spacingMultiplier).setTextDirection(direction());
        boolean isCut = dots != null && keys == null && mostKind == LINES && most != Integer.MAX_VALUE;
        if (isCut) {
            builder.setEllipsize(dots).setEllipsizedWidth(width).setMaxLines(most);
        }
        return builder.build();
    }

    /** Breaks the text into lines for a width. */
    private void makeLayout(int width) {
        int room = width;
        if (scrollsWide) {
            room = Math.max(width, (int) Math.ceil(desired(shown)) + (keys != null ? 2 : 0));
        }
        layout = make(shown, room, ellipsize);
        selection = null;
        if (hint != null && text.length() == 0) {
            if (hintLayout == null || hintLayout.getWidth() != width) {
                hintLayout = make(hint, width, TextUtils.TruncateAt.END);
            }
        } else {
            hintLayout = null;
        }
    }

    private float desired(CharSequence what) {
        return what == null ? 0 : Layout.getDesiredWidth(what, paint);
    }

    public final Layout getLayout() {
        return layout;
    }

    private Layout ready() {
        if (layout == null && getWidth() > 0) {
            makeLayout(Math.max(0, getWidth() - getCompoundPaddingLeft() - getCompoundPaddingRight()));
        }
        return layout;
    }

    public int getLineCount() {
        return layout == null ? 0 : layout.getLineCount();
    }

    public int getLineBounds(int line, Rect bounds) {
        if (ready() == null) {
            return 0;
        }
        int base = layout.getLineBounds(line, bounds);
        int down = getExtendedPaddingTop() + down();
        if (bounds != null) {
            bounds.offset(getCompoundPaddingLeft(), down);
        }
        return base + down;
    }

    @Override
    public int getBaseline() {
        Layout used = usesHint() ? hintLayout : layout;
        return used == null ? super.getBaseline() : getExtendedPaddingTop() + down() + used.getLineBaseline(0);
    }

    private boolean usesHint() {
        return text.length() == 0 && hintLayout != null;
    }

    /** How far the text is below the top of its room. */
    private int down() {
        Layout used = usesHint() ? hintLayout : layout;
        int side = gravity & Gravity.VERTICAL_GRAVITY_MASK;
        if (used == null || side == Gravity.TOP) {
            return 0;
        }
        int rest = getHeight() - getExtendedPaddingTop() - getExtendedPaddingBottom() - used.getHeight();
        return rest <= 0 ? 0 : side == Gravity.BOTTOM ? rest : rest / 2;
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        int widthMode = MeasureSpec.getMode(widthSpec);
        int heightMode = MeasureSpec.getMode(heightSpec);
        int width = MeasureSpec.getSize(widthSpec);
        int height = MeasureSpec.getSize(heightSpec);
        int beside = getCompoundPaddingLeft() + getCompoundPaddingRight();
        if (widthMode != MeasureSpec.EXACTLY) {
            int wanted = (int) Math.ceil(Math.max(desired(shown), text.length() == 0 ? desired(hint) : 0));
            wanted += beside + (keys != null ? 2 : 0);
            if (sides != null) {
                wanted = Math.max(wanted, Math.max(sides.width(1), sides.width(3)) + getPaddingLeft()
                        + getPaddingRight());
            }
            int em = getLineHeight();
            wanted = Math.min(wanted, mostWideKind == EMS ? mostWide * em : mostWide);
            wanted = Math.max(wanted, leastWideKind == EMS ? leastWide * em : leastWide);
            wanted = Math.max(wanted, getSuggestedMinimumWidth());
            width = widthMode == MeasureSpec.AT_MOST ? Math.min(width, wanted) : wanted;
        }
        int room = Math.max(0, width - beside);
        if (autoSize != 0) {
            int most = heightMode == MeasureSpec.UNSPECIFIED ? 1 << 20 : height;
            fitSize(room, most - getExtendedPaddingTop() - getExtendedPaddingBottom());
            layout = null;
        }
        if (layout == null || !scrollsWide && layout.getWidth() != room || scrollsWide && layout.getWidth() < room
                || hint != null && text.length() == 0 && (hintLayout == null || hintLayout.getWidth() != room)) {
            makeLayout(room);
        }
        if (heightMode != MeasureSpec.EXACTLY) {
            int wanted = desiredHeight();
            height = heightMode == MeasureSpec.AT_MOST ? Math.min(height, wanted) : wanted;
        }
        setMeasuredDimension(width, height);
    }

    private int desiredHeight() {
        int around = getExtendedPaddingTop() + getExtendedPaddingBottom();
        int lines = layout.getLineCount();
        int result = mostKind == LINES && lines > most ? layout.getLineTop(most) : layout.getHeight();
        if (usesHint()) {
            result = Math.max(result, hintLayout.getHeight());
        }
        result += around;
        if (sides != null) {
            result = Math.max(result, Math.max(sides.height(0), sides.height(2)) + around);
        }
        if (mostKind == PIXELS) {
            result = Math.min(result, most);
        }
        if (leastKind == PIXELS) {
            result = Math.max(result, least);
        } else if (lines < least) {
            result += (least - lines) * getLineHeight();
        }
        return Math.max(result, getSuggestedMinimumHeight());
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        super.onLayout(isChanged, left, top, right, bottom);
        if (editor != null && isFocused()) {
            bringPointIntoView(getSelectionEnd());
        }
    }

    // ---- Drawing ----

    @Override
    public boolean onPreDraw() {
        return true;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        if (ready() == null) {
            return;
        }
        int left = getCompoundPaddingLeft();
        int top = getExtendedPaddingTop();
        int right = getWidth() - getCompoundPaddingRight();
        int bottom = getHeight() - getExtendedPaddingBottom();
        if (sides != null && !sides.isEmpty()) {
            sides.draw(canvas, this, top, bottom, left, right);
        }
        paint.drawableState = getDrawableState();
        canvas.save();
        boolean isCut = getScrollX() != 0 || getScrollY() != 0 || layout.getHeight() > bottom - top || scrollsWide;
        if (isCut) {
            // The shadow of the letters and slanted letters may go a little over the edge.
            canvas.clipRect(getScrollX() + left - 2, getScrollY() + (getScrollY() == 0 ? 0 : top), getScrollX() + right
                    + 2, getScrollY() + getHeight() - (layout.getHeight() + top > getHeight() ? getPaddingBottom()
                    : 0));
        }
        canvas.translate(left, top + down());
        if (usesHint()) {
            paint.setColor(getCurrentHintTextColor());
            hintLayout.draw(canvas);
        }
        paint.setColor(nowColor);
        int start = getSelectionStart();
        int end = getSelectionEnd();
        boolean isSelected = editor != null && start >= 0 && start != end && (isFocused() || editor.isDragging());
        if (isSelected && selection == null) {
            selection = new Path();
        }
        if (isSelected) {
            selection.reset();
            layout.getSelectionPath(Math.min(start, end), Math.max(start, end), selection);
            behind.setColor(highlight);
        }
        layout.draw(canvas, isSelected ? selection : null, behind, 0);
        if (editor != null && end >= 0 && editor.isCursorShown()) {
            drawCursor(canvas, end);
        }
        canvas.restore();
    }

    private void drawCursor(Canvas canvas, int place) {
        int line = layout.getLineForOffset(place);
        float x = layout.getPrimaryHorizontal(place);
        int top = layout.getLineTop(line);
        int bottom = layout.getLineBottom(line);
        if (cursor != null) {
            int width = Math.max(1, cursor.getIntrinsicWidth());
            cursor.setBounds((int) x - width / 2, top, (int) x - width / 2 + width, bottom);
            cursor.draw(canvas);
            return;
        }
        TypedValue value = new TypedValue();
        boolean hasAccent = getContext().getTheme().resolveAttribute(android.R.attr.colorAccent, value, true);
        behind.setColor(hasAccent && value.type >= TypedValue.TYPE_FIRST_COLOR_INT ? value.data : nowColor);
        canvas.drawRect(x - 1, top, x + 1, bottom, behind);
    }

    @Override
    public void getFocusedRect(Rect result) {
        int place = getSelectionEnd();
        if (ready() == null || place < 0) {
            super.getFocusedRect(result);
            return;
        }
        int line = layout.getLineForOffset(place);
        int x = (int) layout.getPrimaryHorizontal(place) + getCompoundPaddingLeft();
        int down = getTotalPaddingTop();
        result.set(x - 2, layout.getLineTop(line) + down, x + 2, layout.getLineBottom(line) + down);
    }

    // ---- Scrolling ----

    /** Scrolls so that a letter can be seen. */
    public boolean bringPointIntoView(int place) {
        if (place < 0 || ready() == null) {
            return false;
        }
        int line = layout.getLineForOffset(Math.min(place, shown.length()));
        int width = getWidth() - getCompoundPaddingLeft() - getCompoundPaddingRight();
        int height = getHeight() - getExtendedPaddingTop() - getExtendedPaddingBottom();
        int x = getScrollX();
        int y = getScrollY();
        int at = (int) layout.getPrimaryHorizontal(Math.min(place, shown.length()));
        if (layout.getWidth() > width) {
            x = Math.max(at + 2 - width, Math.min(x, Math.max(0, at - 2)));
            x = Math.max(0, Math.min(x, layout.getWidth() - width));
        } else {
            x = 0;
        }
        if (layout.getHeight() > height) {
            y = Math.max(layout.getLineBottom(line) - height, Math.min(y, layout.getLineTop(line)));
            y = Math.max(0, Math.min(y, layout.getHeight() - height));
        } else {
            y = 0;
        }
        boolean isMoved = x != getScrollX() || y != getScrollY();
        if (isMoved) {
            scrollTo(x, y);
        }
        if (isFocused()) {
            Rect area = new Rect();
            getFocusedRect(area);
            requestRectangleOnScreen(area);
        }
        return isMoved;
    }

    public boolean bringPointIntoView(int place, boolean needsFocus) {
        return bringPointIntoView(place);
    }

    @Override
    protected int computeVerticalScrollRange() {
        return layout == null ? super.computeVerticalScrollRange() : layout.getHeight() + getExtendedPaddingTop()
                + getExtendedPaddingBottom();
    }

    @Override
    protected int computeVerticalScrollExtent() {
        return getHeight();
    }

    @Override
    protected int computeHorizontalScrollRange() {
        return layout == null || !scrollsWide ? super.computeHorizontalScrollRange() : layout.getWidth()
                + getCompoundPaddingLeft() + getCompoundPaddingRight();
    }

    public void setScroller(Scroller scroller) {
    }

    public int getOffsetForPosition(float x, float y) {
        if (ready() == null) {
            return -1;
        }
        int line = layout.getLineForVertical((int) (y - getTotalPaddingTop() + getScrollY()));
        return Math.min(text.length(), layout.getOffsetForHorizontal(line, x - getTotalPaddingLeft() + getScrollX()));
    }

    // ---- Selecting ----

    public int getSelectionStart() {
        return Selection.getSelectionStart(text);
    }

    public int getSelectionEnd() {
        return Selection.getSelectionEnd(text);
    }

    public boolean hasSelection() {
        int start = getSelectionStart();
        return start >= 0 && getSelectionEnd() > 0 && start != getSelectionEnd();
    }

    public void setTextIsSelectable(boolean isOn) {
        if (isSelectable == isOn) {
            return;
        }
        isSelectable = isOn;
        setFocusable(isOn);
        setFocusableInTouchMode(isOn);
        setClickable(isOn);
        setLongClickable(isOn);
        editor = isOn ? new TextEditor(this) : keys == null ? null : editor;
        movement = isOn ? ArrowKeyMovementMethod.getInstance() : null;
        setText(text, isOn ? BufferType.SPANNABLE : BufferType.NORMAL);
    }

    public boolean isTextSelectable() {
        return isSelectable;
    }

    public void setSelectAllOnFocus(boolean isOn) {
        selectsAll = isOn;
        if (isOn && !(text instanceof Spannable)) {
            setText(text, BufferType.SPANNABLE);
        }
    }

    public void setCursorVisible(boolean isOn) {
        isCursorVisible = isOn;
        invalidate();
    }

    public boolean isCursorVisible() {
        return isCursorVisible;
    }

    public void setTextCursorDrawable(Drawable drawable) {
        cursor = drawable;
    }

    public void setTextCursorDrawable(int id) {
        setTextCursorDrawable(load(id));
    }

    public Drawable getTextCursorDrawable() {
        return cursor;
    }

    public void setTextSelectHandle(Drawable drawable) {
    }

    public void setTextSelectHandleLeft(Drawable drawable) {
    }

    public void setTextSelectHandleRight(Drawable drawable) {
    }

    public void setCustomSelectionActionModeCallback(ActionMode.Callback callback) {
    }

    public ActionMode.Callback getCustomSelectionActionModeCallback() {
        return null;
    }

    public void setCustomInsertionActionModeCallback(ActionMode.Callback callback) {
    }

    public ActionMode.Callback getCustomInsertionActionModeCallback() {
        return null;
    }

    public boolean onTextContextMenuItem(int id) {
        return editor != null && editor.act(id);
    }

    @Override
    protected void onCreateContextMenu(ContextMenu menu) {
        if (editor != null) {
            if (!isFocused()) {
                requestFocus();
            }
            editor.fill(menu);
        }
        super.onCreateContextMenu(menu);
    }

    // ---- Writing ----

    protected boolean getDefaultEditable() {
        return false;
    }

    protected MovementMethod getDefaultMovementMethod() {
        return null;
    }

    public final MovementMethod getMovementMethod() {
        return movement;
    }

    public final void setMovementMethod(MovementMethod method) {
        if (movement != method) {
            movement = method;
            if (method != null) {
                if (!(text instanceof Spannable)) {
                    setText(text, BufferType.SPANNABLE);
                }
                focusLikeField();
            } else if (keys == null) {
                setFocusable(false);
                setClickable(false);
                setLongClickable(false);
            }
        }
    }

    public final KeyListener getKeyListener() {
        return keys;
    }

    public void setKeyListener(KeyListener listener) {
        keys = listener;
        inputType = listener == null ? InputType.TYPE_NULL : listener.getInputType();
        prepareToWrite();
    }

    private void prepareToWrite() {
        if (keys == null) {
            if (!isSelectable && getDefaultMovementMethod() == null) {
                editor = null;
            }
            return;
        }
        if (editor == null) {
            editor = new TextEditor(this);
        }
        if (movement == null) {
            movement = ArrowKeyMovementMethod.getInstance();
        }
        focusLikeField();
        if (!(text instanceof Editable)) {
            setText(text, BufferType.EDITABLE);
        }
        if (keys instanceof InputFilter) {
            List<InputFilter> all = new ArrayList<>();
            for (InputFilter each : filters) {
                if (!(each instanceof KeyListener)) {
                    all.add(each);
                }
            }
            ((Editable) text).setFilters(all.toArray(new InputFilter[0]));
        }
    }

    public void setInputType(int type) {
        boolean wasPassword = isPassword(inputType);
        inputType = type;
        keys = keysFor(type);
        prepareToWrite();
        boolean isMany = isManyLines(type);
        if (isPassword(type)) {
            setTransformationMethod(PasswordTransformationMethod.getInstance());
        } else if (wasPassword && transformation instanceof PasswordTransformationMethod) {
            setTransformationMethod(isMany ? null : SingleLineTransformationMethod.getInstance());
        }
        if (type != 0 && isSingle == isMany) {
            isSingle = !isMany;
            scrollsWide = !isMany;
            setMaxLines(isMany ? Integer.MAX_VALUE : 1);
        }
    }

    public void setRawInputType(int type) {
        inputType = type;
    }

    public int getInputType() {
        return inputType;
    }

    public void setImeOptions(int options) {
        imeOptions = options;
    }

    public int getImeOptions() {
        return imeOptions;
    }

    public void setImeActionLabel(CharSequence label, int id) {
        imeLabel = label;
        imeId = id;
    }

    public CharSequence getImeActionLabel() {
        return imeLabel;
    }

    public int getImeActionId() {
        return imeId;
    }

    public void setPrivateImeOptions(String options) {
        privateOptions = options;
    }

    public String getPrivateImeOptions() {
        return privateOptions;
    }

    public Bundle getInputExtras(boolean makes) {
        if (inputExtras == null && makes) {
            inputExtras = new Bundle();
        }
        return inputExtras;
    }

    public void setImeHintLocales(LocaleList locales) {
    }

    public final void setShowSoftInputOnFocus(boolean isOn) {
    }

    public final boolean getShowSoftInputOnFocus() {
        return true;
    }

    public void setOnEditorActionListener(OnEditorActionListener listener) {
        onAction = listener;
    }

    /** What the key at the lower right of a phone's keyboard does. Here it is the enter key. */
    public void onEditorAction(int action) {
        if (onAction != null && onAction.onEditorAction(this, action, null)) {
            return;
        }
        if (action == EditorInfo.IME_ACTION_NEXT || action == EditorInfo.IME_ACTION_PREVIOUS) {
            View next = focusSearch(action == EditorInfo.IME_ACTION_NEXT ? FOCUS_FORWARD : FOCUS_BACKWARD);
            if (next != null) {
                next.requestFocus(action == EditorInfo.IME_ACTION_NEXT ? FOCUS_FORWARD : FOCUS_BACKWARD);
            }
        }
    }

    public boolean onPrivateIMECommand(String action, Bundle data) {
        return false;
    }

    public void beginBatchEdit() {
    }

    public void endBatchEdit() {
    }

    public void onBeginBatchEdit() {
    }

    public void onEndBatchEdit() {
    }

    public boolean isInputMethodTarget() {
        return isFocused() && keys != null;
    }

    public boolean isSuggestionsEnabled() {
        return false;
    }

    public void clearComposingText() {
    }

    @Override
    public boolean onCheckIsTextEditor() {
        return keys != null;
    }

    @Override
    public InputConnection onCreateInputConnection(EditorInfo info) {
        if (keys == null) {
            return null;
        }
        info.inputType = inputType;
        info.imeOptions = imeOptions;
        info.hintText = hint;
        info.initialSelStart = getSelectionStart();
        info.initialSelEnd = getSelectionEnd();
        return new BaseInputConnection(this, true) {
            @Override
            public Editable getEditable() {
                return getEditableText();
            }

            @Override
            public boolean performEditorAction(int action) {
                onEditorAction(action);
                return true;
            }

            @Override
            public boolean performContextMenuAction(int id) {
                return onTextContextMenuItem(id);
            }
        };
    }

    public void setFreezesText(boolean isOn) {
        keepsText = isOn;
    }

    public boolean getFreezesText() {
        return keepsText;
    }

    // ---- Events ----

    @Override
    public boolean onKeyPreIme(int code, KeyEvent event) {
        return super.onKeyPreIme(code, event);
    }

    private boolean isEnter(int code) {
        return code == KeyEvent.KEYCODE_ENTER || code == KeyEvent.KEYCODE_NUMPAD_ENTER;
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (!isEnabled() || editor == null) {
            return super.onKeyDown(code, event);
        }
        if (isEnter(code) && keys != null && (!isManyLines(inputType) || imeId != 0)) {
            enter(event);
            return true;
        }
        if (code == KeyEvent.KEYCODE_TAB || isEnter(code) && keys == null) {
            return super.onKeyDown(code, event);
        }
        if (keys != null && text instanceof Editable && keys.onKeyDown(this, (Editable) text, code, event)) {
            return true;
        }
        if (editor.key(code, event)) {
            return true;
        }
        return super.onKeyDown(code, event);
    }

    private void enter(KeyEvent event) {
        int action = imeOptions & EditorInfo.IME_MASK_ACTION;
        if (onAction != null) {
            int told = imeId != 0 ? imeId : action;
            if (onAction.onEditorAction(this, action == 0 && imeId == 0 ? EditorInfo.IME_NULL : told, event)) {
                return;
            }
        }
        if (hasOnClickListeners()) {
            return;
        }
        if (action == EditorInfo.IME_ACTION_UNSPECIFIED || action == EditorInfo.IME_ACTION_NEXT) {
            View next = focusSearch(FOCUS_DOWN);
            if (next instanceof EditText) {
                next.requestFocus(FOCUS_DOWN);
            }
        }
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        if (isEnabled() && editor != null && isEnter(code) && keys != null) {
            return true;
        }
        return super.onKeyUp(code, event);
    }

    @Override
    public boolean onKeyShortcut(int code, KeyEvent event) {
        boolean isPlain = event.isCtrlPressed() && !event.isAltPressed();
        return editor != null && isPlain && editor.shortcut(code) || super.onKeyShortcut(code, event);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        boolean hadFocus = isFocused();
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN) {
            wasFocusedByTouch = !hadFocus;
        }
        boolean isLink = movement != null && editor == null && text instanceof Spannable && isEnabled() && layout
                != null && movement.onTouchEvent(this, (Spannable) text, event);
        if (editor == null || !isEnabled()) {
            return super.onTouchEvent(event) | isLink;
        }
        if (event.getActionMasked() == MotionEvent.ACTION_DOWN && !hadFocus && isFocusableInTouchMode()) {
            requestFocus();
        }
        boolean isHandled = super.onTouchEvent(event);
        boolean isWhole = wasFocusedByTouch && selectsAll;
        if (text instanceof Spannable && !isWhole) {
            isHandled |= editor.touch(event);
        }
        if (movement instanceof LinkMovementMethod && !hasSelection()) {
            movement.onTouchEvent(this, (Spannable) text, event);
        }
        return isHandled;
    }

    @Override
    public boolean onGenericMotionEvent(MotionEvent event) {
        if (event.getAction() == MotionEvent.ACTION_SCROLL && editor != null && layout != null) {
            int room = getHeight() - getExtendedPaddingTop() - getExtendedPaddingBottom();
            int rest = layout.getHeight() - room;
            if (rest > 0) {
                int next = (int) (getScrollY() - event.getAxisValue(MotionEvent.AXIS_VSCROLL) * getLineHeight() * 3);
                next = Math.max(0, Math.min(next, rest));
                if (next != getScrollY()) {
                    scrollTo(getScrollX(), next);
                    return true;
                }
            }
        }
        return super.onGenericMotionEvent(event);
    }

    @Override
    protected void onFocusChanged(boolean hasFocus, int direction, Rect from) {
        super.onFocusChanged(hasFocus, direction, from);
        if (editor != null) {
            if (hasFocus) {
                if (text instanceof Spannable) {
                    if (selectsAll) {
                        Selection.selectAll((Spannable) text);
                    } else if (getSelectionEnd() < 0) {
                        Selection.setSelection((Spannable) text, text.length());
                    }
                }
                editor.awake();
            } else {
                editor.rest();
            }
            invalidate();
        }
        if (hasError) {
            showError(hasFocus);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (editor != null && hasFocus && isFocused()) {
            editor.awake();
        }
        if (editor != null) {
            invalidate();
        }
    }

    @Override
    public void setEnabled(boolean isEnabled) {
        super.setEnabled(isEnabled);
        if (color != null) {
            refreshColors();
        }
    }

    // ---- Errors ----

    private PopupWindow errorPopup;

    public CharSequence getError() {
        return error;
    }

    public void setError(CharSequence error) {
        Drawable icon = error == null ? null : whole(getContext().getDrawable(uno.R.drawable.look_warning));
        if (icon != null) {
            icon.mutate().setTint(0xFFD93A2B);
        }
        setError(error, icon);
    }

    public void setError(CharSequence error, Drawable icon) {
        if (error == null && !hasError) {
            return;
        }
        if (!hasError) {
            errorBefore = sides == null ? null : sides.all[2];
        }
        hasError = error != null;
        this.error = error;
        side(2, hasError ? icon : errorBefore);
        showError(hasError && isFocused());
        measureAgain();
    }

    private void showError(boolean isShown) {
        if (errorPopup != null) {
            errorPopup.dismiss();
            errorPopup = null;
        }
        if (isShown && isAttachedToWindow()) {
            TextView label = new TextView(getContext());
            label.setText(error);
            label.setTextColor(0xFFFFFFFF);
            label.setPadding(12, 8, 12, 8);
            android.graphics.drawable.GradientDrawable back = new android.graphics.drawable.GradientDrawable();
            back.setColor(0xFFB3261E);
            back.setCornerRadius(8);
            label.setBackground(back);
            errorPopup = new PopupWindow(label, -2, -2);
            errorPopup.showAsDropDown(this, 0, 2, Gravity.END);
        }
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        if (editor != null) {
            editor.rest();
        }
        if (errorPopup != null) {
            errorPopup.dismiss();
            errorPopup = null;
        }
    }

    // ---- Keeping the text ----

    @Override
    public Parcelable onSaveInstanceState() {
        Parcelable above = super.onSaveInstanceState();
        boolean keeps = keepsText || getDefaultEditable();
        int start = getSelectionStart();
        if (!keeps && start < 0) {
            return above;
        }
        SavedState state = new SavedState(above);
        state.start = start;
        state.end = getSelectionEnd();
        if (keeps) {
            state.text = text instanceof Spanned ? new android.text.SpannedString(text) : text.toString();
        }
        return state;
    }

    @Override
    public void onRestoreInstanceState(Parcelable saved) {
        if (!(saved instanceof SavedState)) {
            super.onRestoreInstanceState(saved);
            return;
        }
        SavedState state = (SavedState) saved;
        super.onRestoreInstanceState(state.getSuperState());
        if (state.text != null) {
            setText(state.text);
        }
        if (text instanceof Spannable && state.start >= 0 && state.end >= 0 && Math.max(state.start, state.end)
                <= text.length()) {
            Selection.setSelection((Spannable) text, state.start, state.end);
        }
    }

    @Override
    public CharSequence getAccessibilityClassName() {
        return TextView.class.getName();
    }
}
