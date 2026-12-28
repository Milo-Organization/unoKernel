package android.app;

import android.content.Context;
import android.content.DialogInterface;
import android.database.Cursor;
import android.graphics.drawable.Drawable;
import android.os.Bundle;
import android.os.Message;
import android.view.ContextThemeWrapper;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.AbsListView;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.ListAdapter;
import android.widget.ListView;
import android.widget.SimpleCursorAdapter;
import android.widget.TextView;

/** A dialog with a title, a text or a list, and up to three buttons. */
public class AlertDialog extends Dialog implements DialogInterface {
    public static final int THEME_DEVICE_DEFAULT_DARK = 4;
    public static final int THEME_DEVICE_DEFAULT_LIGHT = 5;
    public static final int THEME_HOLO_DARK = 2;
    public static final int THEME_HOLO_LIGHT = 3;
    public static final int THEME_TRADITIONAL = 1;
    private static final int[] BUTTONS = {android.R.id.button1, android.R.id.button2, android.R.id.button3};

    private CharSequence title;
    private CharSequence message;
    private Drawable icon;
    private View head;
    private View view;
    private int viewId;
    private boolean hasPadding;
    private int[] padding;
    private ListView list;
    private final CharSequence[] texts = new CharSequence[3];
    private final OnClickListener[] listeners = new OnClickListener[3];
    private final Message[] messages = new Message[3];
    private boolean isMade;

    protected AlertDialog(Context context) {
        this(context, 0);
    }

    protected AlertDialog(Context context, boolean isCancelable, OnCancelListener listener) {
        this(context, 0);
        setCancelable(isCancelable);
        setOnCancelListener(listener);
    }

    protected AlertDialog(Context context, int theme) {
        super(context, theme(context, theme));
    }

    /** The numbers from 1 to 5 stand for themes from long ago. */
    private static int theme(Context context, int theme) {
        if (theme >= 0x01000000) {
            return theme;
        }
        if (theme == THEME_DEVICE_DEFAULT_DARK || theme == THEME_HOLO_DARK) {
            return android.R.style.Theme_DeviceDefault_Dialog_Alert;
        }
        if (theme == THEME_DEVICE_DEFAULT_LIGHT || theme == THEME_HOLO_LIGHT) {
            return android.R.style.Theme_DeviceDefault_Light_Dialog_Alert;
        }
        return attribute(context, android.R.attr.alertDialogTheme, android.R.style.Theme_DeviceDefault_Dialog_Alert);
    }

    public Button getButton(int which) {
        return isMade ? findViewById(BUTTONS[-which - 1]) : null;
    }

    public ListView getListView() {
        return list;
    }

    @Override
    public void setTitle(CharSequence title) {
        super.setTitle(title);
        this.title = title;
        refresh();
    }

    public void setCustomTitle(View view) {
        head = view;
        refresh();
    }

    public void setMessage(CharSequence message) {
        this.message = message;
        refresh();
    }

    public void setView(View view) {
        this.view = view;
        viewId = 0;
        hasPadding = false;
        refresh();
    }

    public void setView(View view, int left, int top, int right, int bottom) {
        this.view = view;
        viewId = 0;
        hasPadding = true;
        padding = new int[] {left, top, right, bottom};
        refresh();
    }

    public void setButton(int which, CharSequence text, OnClickListener listener) {
        texts[-which - 1] = text;
        listeners[-which - 1] = listener;
        messages[-which - 1] = null;
        refresh();
    }

    public void setButton(int which, CharSequence text, Message message) {
        texts[-which - 1] = text;
        listeners[-which - 1] = null;
        messages[-which - 1] = message;
        refresh();
    }

    public void setButton(int which, CharSequence text, Drawable icon, OnClickListener listener) {
        setButton(which, text, listener);
    }

    @Deprecated
    public void setButton(CharSequence text, OnClickListener listener) {
        setButton(BUTTON_POSITIVE, text, listener);
    }

    @Deprecated
    public void setButton2(CharSequence text, OnClickListener listener) {
        setButton(BUTTON_NEGATIVE, text, listener);
    }

    @Deprecated
    public void setButton3(CharSequence text, OnClickListener listener) {
        setButton(BUTTON_NEUTRAL, text, listener);
    }

    public void setIcon(int id) {
        setIcon(id == 0 ? null : getContext().getDrawable(id));
    }

    public void setIcon(Drawable icon) {
        this.icon = icon;
        refresh();
    }

    public void setIconAttribute(int attribute) {
        setIcon(attribute(getContext(), attribute, 0));
    }

    public void setInverseBackgroundForced(boolean isOn) {
    }

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        requestWindowFeature(android.view.Window.FEATURE_NO_TITLE);
        setContentView(uno.R.layout.look_dialog);
        isMade = true;
        refresh();
        if (viewId != 0) {
            view = LayoutInflater.from(getContext()).inflate(viewId, findViewById(android.R.id.custom), false);
        }
        FrameLayout custom = findViewById(android.R.id.custom);
        if (view != null) {
            if (view.getParent() instanceof ViewGroup) {
                ((ViewGroup) view.getParent()).removeView(view);
            }
            custom.addView(view, new FrameLayout.LayoutParams(-1, -2));
            if (hasPadding) {
                custom.setPadding(padding[0], padding[1], padding[2], padding[3]);
            }
        }
        if (list != null) {
            FrameLayout middle = findViewById(uno.R.id.look_middle);
            findViewById(uno.R.id.look_scroll).setVisibility(View.GONE);
            middle.addView(list, new FrameLayout.LayoutParams(-1, -2));
        }
        for (int i = 0; i < 3; i++) {
            int which = -i - 1;
            findViewById(BUTTONS[i]).setOnClickListener(button -> click(which));
        }
    }

    private void click(int which) {
        Message message = messages[-which - 1];
        if (message != null) {
            Message.obtain(message).sendToTarget();
        } else if (listeners[-which - 1] != null) {
            listeners[-which - 1].onClick(this, which);
        }
        dismiss();
    }

    /** Shows what was said last. */
    private void refresh() {
        if (!isMade) {
            return;
        }
        ViewGroup top = findViewById(uno.R.id.look_head);
        TextView titleView = findViewById(uno.R.id.look_title);
        ImageView iconView = findViewById(android.R.id.icon);
        if (head != null) {
            if (head.getParent() == null) {
                top.removeAllViews();
                top.setPadding(0, 0, 0, 0);
                top.addView(head, new ViewGroup.LayoutParams(-1, -2));
            }
        } else {
            titleView.setText(title);
            iconView.setImageDrawable(icon);
            iconView.setVisibility(icon == null ? View.GONE : View.VISIBLE);
        }
        boolean hasTitle = head != null || title != null && title.length() > 0;
        top.setVisibility(hasTitle ? View.VISIBLE : View.GONE);
        TextView messageView = findViewById(android.R.id.message);
        messageView.setText(message);
        messageView.setVisibility(message == null ? View.GONE : View.VISIBLE);
        if (!hasTitle) {
            messageView.setPadding(messageView.getPaddingLeft(), 24, messageView.getPaddingRight(), messageView
                    .getPaddingBottom());
        }
        boolean hasButtons = false;
        for (int i = 0; i < 3; i++) {
            Button button = findViewById(BUTTONS[i]);
            boolean isThere = texts[i] != null && texts[i].length() > 0;
            button.setText(texts[i]);
            button.setVisibility(isThere ? View.VISIBLE : View.GONE);
            hasButtons |= isThere;
        }
        findViewById(uno.R.id.look_buttons).setVisibility(hasButtons ? View.VISIBLE : View.GONE);
    }

    public static class Builder {
        private final Context context;
        private final int theme;
        private CharSequence title;
        private CharSequence message;
        private Drawable icon;
        private View head;
        private View view;
        private int viewId;
        private final CharSequence[] texts = new CharSequence[3];
        private final OnClickListener[] listeners = new OnClickListener[3];
        private boolean isCancelable = true;
        private OnCancelListener onCancel;
        private OnDismissListener onDismiss;
        private OnKeyListener onKey;
        private CharSequence[] items;
        private ListAdapter adapter;
        private OnClickListener onItem;
        private OnMultiChoiceClickListener onChecked;
        private boolean[] checked;
        private int mode = AbsListView.CHOICE_MODE_NONE;
        private int checkedItem = -1;
        private AdapterView.OnItemSelectedListener onSelected;

        public Builder(Context context) {
            this(context, 0);
        }

        public Builder(Context context, int theme) {
            this.theme = theme;
            this.context = new ContextThemeWrapper(context, theme(context, theme));
        }

        public Context getContext() {
            return context;
        }

        public Builder setTitle(int id) {
            return setTitle(context.getText(id));
        }

        public Builder setTitle(CharSequence title) {
            this.title = title;
            return this;
        }

        public Builder setCustomTitle(View view) {
            head = view;
            return this;
        }

        public Builder setMessage(int id) {
            return setMessage(context.getText(id));
        }

        public Builder setMessage(CharSequence message) {
            this.message = message;
            return this;
        }

        public Builder setIcon(int id) {
            return setIcon(id == 0 ? null : context.getDrawable(id));
        }

        public Builder setIcon(Drawable icon) {
            this.icon = icon;
            return this;
        }

        public Builder setIconAttribute(int attribute) {
            return setIcon(attribute(context, attribute, 0));
        }

        private Builder button(int place, CharSequence text, OnClickListener listener) {
            texts[place] = text;
            listeners[place] = listener;
            return this;
        }

        public Builder setPositiveButton(int id, OnClickListener listener) {
            return button(0, context.getText(id), listener);
        }

        public Builder setPositiveButton(CharSequence text, OnClickListener listener) {
            return button(0, text, listener);
        }

        public Builder setNegativeButton(int id, OnClickListener listener) {
            return button(1, context.getText(id), listener);
        }

        public Builder setNegativeButton(CharSequence text, OnClickListener listener) {
            return button(1, text, listener);
        }

        public Builder setNeutralButton(int id, OnClickListener listener) {
            return button(2, context.getText(id), listener);
        }

        public Builder setNeutralButton(CharSequence text, OnClickListener listener) {
            return button(2, text, listener);
        }

        public Builder setCancelable(boolean isCancelable) {
            this.isCancelable = isCancelable;
            return this;
        }

        public Builder setOnCancelListener(OnCancelListener listener) {
            onCancel = listener;
            return this;
        }

        public Builder setOnDismissListener(OnDismissListener listener) {
            onDismiss = listener;
            return this;
        }

        public Builder setOnKeyListener(OnKeyListener listener) {
            onKey = listener;
            return this;
        }

        public Builder setItems(int id, OnClickListener listener) {
            return setItems(context.getResources().getTextArray(id), listener);
        }

        public Builder setItems(CharSequence[] items, OnClickListener listener) {
            this.items = items;
            onItem = listener;
            return this;
        }

        public Builder setAdapter(ListAdapter adapter, OnClickListener listener) {
            this.adapter = adapter;
            onItem = listener;
            return this;
        }

        public Builder setCursor(Cursor cursor, OnClickListener listener, String column) {
            adapter = new SimpleCursorAdapter(context, android.R.layout.simple_list_item_1, cursor, new String[] {
                column}, new int[] {android.R.id.text1});
            onItem = listener;
            return this;
        }

        public Builder setMultiChoiceItems(int id, boolean[] checked, OnMultiChoiceClickListener listener) {
            return setMultiChoiceItems(context.getResources().getTextArray(id), checked, listener);
        }

        public Builder setMultiChoiceItems(CharSequence[] items, boolean[] checked,
                OnMultiChoiceClickListener listener) {
            this.items = items;
            this.checked = checked;
            onChecked = listener;
            mode = AbsListView.CHOICE_MODE_MULTIPLE;
            return this;
        }

        public Builder setSingleChoiceItems(int id, int checkedItem, OnClickListener listener) {
            return setSingleChoiceItems(context.getResources().getTextArray(id), checkedItem, listener);
        }

        public Builder setSingleChoiceItems(CharSequence[] items, int checkedItem, OnClickListener listener) {
            this.items = items;
            this.checkedItem = checkedItem;
            onItem = listener;
            mode = AbsListView.CHOICE_MODE_SINGLE;
            return this;
        }

        public Builder setSingleChoiceItems(ListAdapter adapter, int checkedItem, OnClickListener listener) {
            this.adapter = adapter;
            this.checkedItem = checkedItem;
            onItem = listener;
            mode = AbsListView.CHOICE_MODE_SINGLE;
            return this;
        }

        public Builder setOnItemSelectedListener(AdapterView.OnItemSelectedListener listener) {
            onSelected = listener;
            return this;
        }

        public Builder setView(int id) {
            viewId = id;
            view = null;
            return this;
        }

        public Builder setView(View view) {
            this.view = view;
            viewId = 0;
            return this;
        }

        public Builder setInverseBackgroundForced(boolean isOn) {
            return this;
        }

        private ListView list(AlertDialog dialog) {
            ListView list = new ListView(dialog.getContext());
            list.setDivider(null);
            int layout = mode == AbsListView.CHOICE_MODE_SINGLE ? android.R.layout.simple_list_item_single_choice
                    : mode == AbsListView.CHOICE_MODE_MULTIPLE ? android.R.layout.simple_list_item_multiple_choice
                    : android.R.layout.simple_list_item_1;
            list.setAdapter(adapter != null ? adapter : new ArrayAdapter<>(dialog.getContext(), layout,
                    android.R.id.text1, items));
            list.setChoiceMode(mode);
            if (checkedItem >= 0) {
                list.setItemChecked(checkedItem, true);
                list.setSelection(checkedItem);
            }
            for (int i = 0; checked != null && i < checked.length; i++) {
                list.setItemChecked(i, checked[i]);
            }
            list.setOnItemClickListener((parent, row, place, id) -> {
                if (onChecked != null) {
                    if (checked != null) {
                        checked[place] = list.isItemChecked(place);
                    }
                    onChecked.onClick(dialog, place, list.isItemChecked(place));
                } else if (onItem != null) {
                    onItem.onClick(dialog, place);
                }
                if (mode == AbsListView.CHOICE_MODE_NONE) {
                    dialog.dismiss();
                }
            });
            list.setOnItemSelectedListener(onSelected);
            return list;
        }

        public AlertDialog create() {
            Context base = ((ContextThemeWrapper) context).getBaseContext();
            AlertDialog dialog = new AlertDialog(base, theme);
            dialog.title = title;
            dialog.getWindow().setTitle(title);
            dialog.message = message;
            dialog.icon = icon;
            dialog.head = head;
            dialog.view = view;
            dialog.viewId = viewId;
            for (int i = 0; i < 3; i++) {
                dialog.texts[i] = texts[i];
                dialog.listeners[i] = listeners[i];
            }
            if (items != null || adapter != null) {
                dialog.list = list(dialog);
            }
            dialog.setCancelable(isCancelable);
            dialog.setCanceledOnTouchOutside(isCancelable);
            dialog.setCancelable(isCancelable);
            dialog.setOnCancelListener(onCancel);
            dialog.setOnDismissListener(onDismiss);
            dialog.setOnKeyListener(onKey);
            return dialog;
        }

        public AlertDialog show() {
            AlertDialog dialog = create();
            dialog.show();
            return dialog;
        }
    }
}
