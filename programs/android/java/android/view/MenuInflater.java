package android.view;

import android.content.Context;
import android.content.res.Resources;
import android.content.res.TypedArray;
import android.content.res.XmlResourceParser;
import java.io.IOException;
import org.xmlpull.v1.XmlPullParser;
import org.xmlpull.v1.XmlPullParserException;

public class MenuInflater {
    private static final int[] GROUP = {android.R.attr.id, android.R.attr.menuCategory,
        android.R.attr.orderInCategory, android.R.attr.checkableBehavior, android.R.attr.visible,
        android.R.attr.enabled};
    private static final int[] ITEM = {android.R.attr.id, android.R.attr.menuCategory,
        android.R.attr.orderInCategory, android.R.attr.title, android.R.attr.titleCondensed, android.R.attr.icon,
        android.R.attr.alphabeticShortcut, android.R.attr.numericShortcut, android.R.attr.checkable,
        android.R.attr.checked, android.R.attr.visible, android.R.attr.enabled, android.R.attr.showAsAction,
        android.R.attr.onClick, android.R.attr.actionLayout, android.R.attr.actionViewClass,
        android.R.attr.contentDescription, android.R.attr.tooltipText, android.R.attr.iconTint};

    private final Context context;

    public MenuInflater(Context context) {
        this.context = context;
    }

    public void inflate(int id, Menu menu) {
        try (XmlResourceParser parser = context.getResources().getLayout(id)) {
            while (parser.getEventType() != XmlPullParser.START_TAG) {
                parser.next();
            }
            read(parser, menu, new int[] {Menu.NONE, 0, 0, 0, 1, 1});
        } catch (XmlPullParserException | IOException error) {
            throw new InflateException("Error inflating menu XML", error);
        }
    }

    /** Reads what is in a menu or a group. The numbers are what the group says about its items. */
    private void read(XmlResourceParser parser, Menu menu, int[] group) throws XmlPullParserException, IOException {
        int depth = parser.getDepth();
        for (int event = parser.next(); event != XmlPullParser.END_DOCUMENT; event = parser.next()) {
            if (event == XmlPullParser.END_TAG && parser.getDepth() <= depth) {
                return;
            }
            if (event != XmlPullParser.START_TAG) {
                continue;
            }
            if (parser.getName().equals("group")) {
                TypedArray values = context.obtainStyledAttributes(parser, GROUP);
                int[] inner = {values.getResourceId(0, Menu.NONE), values.getInt(1, 0), values.getInt(2, 0),
                    values.getInt(3, 0), values.getBoolean(4, true) ? 1 : 0, values.getBoolean(5, true) ? 1 : 0};
                values.recycle();
                read(parser, menu, inner);
                if (inner[3] != 0) {
                    menu.setGroupCheckable(inner[0], true, inner[3] == 2);
                }
            } else if (parser.getName().equals("item")) {
                item(parser, menu, group);
            }
        }
    }

    private void item(XmlResourceParser parser, Menu menu, int[] group) throws XmlPullParserException, IOException {
        TypedArray values = context.obtainStyledAttributes(parser, ITEM);
        int order = values.getInt(1, group[1]) & 0xFFFF0000 | values.getInt(2, group[2]) & 0xFFFF;
        int id = values.getResourceId(0, Menu.NONE);
        CharSequence title = values.getText(3);
        // Whether there is another menu inside shows only later.
        int depth = parser.getDepth();
        int event = parser.next();
        while (event == XmlPullParser.TEXT) {
            event = parser.next();
        }
        boolean hasMenu = event == XmlPullParser.START_TAG && parser.getName().equals("menu");
        SubMenu inner = hasMenu ? menu.addSubMenu(group[0], id, order, title) : null;
        MenuItem item = inner == null ? menu.add(group[0], id, order, title) : inner.getItem();
        fill(item, values, group);
        values.recycle();
        if (hasMenu) {
            read(parser, inner, new int[] {Menu.NONE, 0, 0, 0, 1, 1});
        }
        while (!(parser.getEventType() == XmlPullParser.END_TAG && parser.getDepth() <= depth)) {
            parser.next();
        }
    }

    private void fill(MenuItem item, TypedArray values, int[] group) {
        item.setTitleCondensed(values.getText(4));
        if (values.hasValue(5)) {
            item.setIcon(values.getDrawable(5));
        }
        String letter = values.getString(6);
        if (letter != null && !letter.isEmpty()) {
            item.setAlphabeticShortcut(letter.charAt(0));
        }
        String number = values.getString(7);
        if (number != null && !number.isEmpty()) {
            item.setNumericShortcut(number.charAt(0));
        }
        if (values.getBoolean(8, false)) {
            item.setCheckable(true);
        }
        item.setChecked(values.getBoolean(9, false));
        item.setVisible(values.getBoolean(10, group[4] != 0));
        item.setEnabled(values.getBoolean(11, group[5] != 0));
        int how = values.getInt(12, -1);
        if (how >= 0) {
            item.setShowAsAction(how);
        }
        String method = values.getString(13);
        if (method != null) {
            item.setOnMenuItemClickListener(clicked -> call(method, clicked));
        }
        int layout = values.getResourceId(14, 0);
        String kind = values.getString(15);
        if (layout != 0) {
            item.setActionView(layout);
        } else if (kind != null) {
            try {
                item.setActionView((View) Class.forName(kind, true, context.getClassLoader()).getConstructor(
                        Context.class).newInstance(context));
            } catch (ReflectiveOperationException error) {
                throw new InflateException(error.getMessage(), error);
            }
        }
        item.setContentDescription(values.getText(16));
        item.setTooltipText(values.getText(17));
        if (values.hasValue(18)) {
            item.setIconTintList(values.getColorStateList(18));
        }
    }

    private boolean call(String name, MenuItem item) {
        try {
            Object result = context.getClass().getMethod(name, MenuItem.class).invoke(context, item);
            return !(result instanceof Boolean) || (Boolean) result;
        } catch (ReflectiveOperationException error) {
            throw new RuntimeException(error);
        }
    }
}
