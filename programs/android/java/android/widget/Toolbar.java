package android.widget;

import android.app.ActionBar;
import android.content.Context;
import android.content.res.TypedArray;
import android.graphics.drawable.Drawable;
import android.text.TextUtils;
import android.util.AttributeSet;
import android.view.ContextThemeWrapper;
import android.view.Gravity;
import android.view.Menu;
import android.view.MenuInflater;
import android.view.MenuItem;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.List;
import uno.MenuLine;
import uno.MenuList;
import uno.MenuPopup;

/** A bar with a button to go back, a title, and the lines of a menu as buttons. */
public class Toolbar extends ViewGroup {
    private static final int UNSET = Integer.MIN_VALUE;

    public interface OnMenuItemClickListener {
        boolean onMenuItemClick(MenuItem item);
    }

    public static class LayoutParams extends ActionBar.LayoutParams {
        boolean isOwn;

        public LayoutParams(Context context, AttributeSet attributes) {
            super(context, attributes);
        }

        public LayoutParams(int width, int height) {
            super(width, height);
            gravity = Gravity.CENTER_VERTICAL | Gravity.START;
        }

        public LayoutParams(int width, int height, int gravity) {
            super(width, height);
            this.gravity = gravity;
        }

        public LayoutParams(int gravity) {
            this(WRAP_CONTENT, MATCH_PARENT, gravity);
        }

        public LayoutParams(LayoutParams other) {
            super((ActionBar.LayoutParams) other);
        }

        public LayoutParams(ActionBar.LayoutParams other) {
            super(other);
        }

        public LayoutParams(MarginLayoutParams other) {
            super((ViewGroup.LayoutParams) other);
            leftMargin = other.leftMargin;
            topMargin = other.topMargin;
            rightMargin = other.rightMargin;
            bottomMargin = other.bottomMargin;
        }

        public LayoutParams(ViewGroup.LayoutParams other) {
            super(other);
        }
    }

    private ImageButton back;
    private ImageView logo;
    private TextView titleView;
    private TextView subtitleView;
    private LinearLayout buttons;
    private CharSequence title;
    private CharSequence subtitle;
    private int titleLook;
    private int subtitleLook;
    private int titleColor;
    private int subtitleColor;
    private boolean hasTitleColor;
    private boolean hasSubtitleColor;
    private Drawable moreIcon;
    private Drawable collapseIcon;
    private CharSequence collapseText;
    private CharSequence backText;
    private OnClickListener onBack;
    private OnMenuItemClickListener onMenu;
    private MenuList own;
    private MenuList menu;
    private MenuPopup popup;
    private MenuLine expanded;
    private boolean isRefreshing;
    private int popupTheme;
    private int gravity = Gravity.START | Gravity.CENTER_VERTICAL;
    private int insetStart;
    private int insetEnd;
    private int insetStartWithBack = UNSET;
    private int insetEndWithButtons = UNSET;
    private int marginStart;
    private int marginTop;
    private int marginEnd;
    private int marginBottom;

    public Toolbar(Context context) {
        this(context, null);
    }

    public Toolbar(Context context, AttributeSet attributes) {
        this(context, attributes, android.R.attr.toolbarStyle);
    }

    public Toolbar(Context context, AttributeSet attributes, int fromTheme) {
        this(context, attributes, fromTheme, 0);
    }

    public Toolbar(Context context, AttributeSet attributes, int fromTheme, int style) {
        super(context, attributes, fromTheme, style);
        TypedArray values = context.obtainStyledAttributes(attributes, new int[] {android.R.attr.title,
            android.R.attr.subtitle, android.R.attr.titleTextAppearance, android.R.attr.subtitleTextAppearance,
            android.R.attr.titleTextColor, android.R.attr.subtitleTextColor, android.R.attr.navigationIcon,
            android.R.attr.navigationContentDescription, android.R.attr.logo, android.R.attr.collapseIcon,
            android.R.attr.collapseContentDescription, android.R.attr.popupTheme, android.R.attr.contentInsetStart,
            android.R.attr.contentInsetEnd, android.R.attr.contentInsetStartWithNavigation,
            android.R.attr.contentInsetEndWithActions, android.R.attr.titleMargin, android.R.attr.titleMarginStart,
            android.R.attr.titleMarginTop, android.R.attr.titleMarginEnd, android.R.attr.titleMarginBottom,
            android.R.attr.gravity}, fromTheme, style);
        titleLook = values.getResourceId(2, 0);
        subtitleLook = values.getResourceId(3, 0);
        if (values.hasValue(4)) {
            setTitleTextColor(values.getColor(4, 0));
        }
        if (values.hasValue(5)) {
            setSubtitleTextColor(values.getColor(5, 0));
        }
        collapseIcon = values.getDrawable(9);
        collapseText = values.getText(10);
        popupTheme = values.getResourceId(11, 0);
        insetStart = values.getDimensionPixelOffset(12, 0);
        insetEnd = values.getDimensionPixelOffset(13, 0);
        insetStartWithBack = values.getDimensionPixelOffset(14, UNSET);
        insetEndWithButtons = values.getDimensionPixelOffset(15, UNSET);
        int margin = values.getDimensionPixelOffset(16, 0);
        marginStart = values.getDimensionPixelOffset(17, margin);
        marginTop = values.getDimensionPixelOffset(18, margin);
        marginEnd = values.getDimensionPixelOffset(19, margin);
        marginBottom = values.getDimensionPixelOffset(20, margin);
        gravity = values.getInt(21, gravity);
        setTitle(values.getText(0));
        setSubtitle(values.getText(1));
        setNavigationIcon(values.getDrawable(6));
        setNavigationContentDescription(values.getText(7));
        setLogo(values.getDrawable(8));
        values.recycle();
    }

    private void addOwn(View view, int width, int height) {
        LayoutParams params = new LayoutParams(width, height);
        params.isOwn = true;
        addView(view, params);
    }

    // ---- Title ----

    private TextView text(TextView old, CharSequence text, int look, boolean hasColor, int color) {
        TextView view = old;
        if (view == null) {
            view = new TextView(getContext());
            view.setSingleLine();
            view.setEllipsize(TextUtils.TruncateAt.END);
            if (look != 0) {
                view.setTextAppearance(look);
            }
            if (hasColor) {
                view.setTextColor(color);
            }
            addOwn(view, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        }
        view.setText(text);
        view.setVisibility(TextUtils.isEmpty(text) ? GONE : VISIBLE);
        return view;
    }

    public void setTitle(CharSequence text) {
        title = text;
        if (titleView != null || !TextUtils.isEmpty(text)) {
            titleView = text(titleView, text, titleLook, hasTitleColor, titleColor);
        }
    }

    public void setTitle(int id) {
        setTitle(getContext().getText(id));
    }

    public CharSequence getTitle() {
        return title;
    }

    public void setSubtitle(CharSequence text) {
        subtitle = text;
        if (subtitleView != null || !TextUtils.isEmpty(text)) {
            subtitleView = text(subtitleView, text, subtitleLook, hasSubtitleColor, subtitleColor);
        }
    }

    public void setSubtitle(int id) {
        setSubtitle(getContext().getText(id));
    }

    public CharSequence getSubtitle() {
        return subtitle;
    }

    public void setTitleTextAppearance(Context context, int id) {
        titleLook = id;
        if (titleView != null) {
            titleView.setTextAppearance(id);
        }
    }

    public void setSubtitleTextAppearance(Context context, int id) {
        subtitleLook = id;
        if (subtitleView != null) {
            subtitleView.setTextAppearance(id);
        }
    }

    public void setTitleTextColor(int color) {
        titleColor = color;
        hasTitleColor = true;
        if (titleView != null) {
            titleView.setTextColor(color);
        }
    }

    public void setSubtitleTextColor(int color) {
        subtitleColor = color;
        hasSubtitleColor = true;
        if (subtitleView != null) {
            subtitleView.setTextColor(color);
        }
    }

    public void setTitleMargin(int start, int top, int end, int bottom) {
        marginStart = start;
        marginTop = top;
        marginEnd = end;
        marginBottom = bottom;
        requestLayout();
    }

    public int getTitleMarginStart() {
        return marginStart;
    }

    public void setTitleMarginStart(int margin) {
        marginStart = margin;
        requestLayout();
    }

    public int getTitleMarginTop() {
        return marginTop;
    }

    public void setTitleMarginTop(int margin) {
        marginTop = margin;
        requestLayout();
    }

    public int getTitleMarginEnd() {
        return marginEnd;
    }

    public void setTitleMarginEnd(int margin) {
        marginEnd = margin;
        requestLayout();
    }

    public int getTitleMarginBottom() {
        return marginBottom;
    }

    public void setTitleMarginBottom(int margin) {
        marginBottom = margin;
        requestLayout();
    }

    // ---- The button at the start and the logo ----

    public void setNavigationIcon(Drawable icon) {
        if (back == null && icon != null) {
            back = new ImageButton(getContext(), null, 0, uno.R.style.Look_Widget_Toolbar_Button_Navigation);
            back.setOnClickListener(view -> {
                if (expanded != null) {
                    collapseActionView();
                } else if (onBack != null) {
                    onBack.onClick(view);
                }
            });
            back.setContentDescription(backText);
            addOwn(back, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        }
        if (back != null) {
            back.setImageDrawable(icon);
            back.setVisibility(icon == null ? GONE : VISIBLE);
        }
    }

    public void setNavigationIcon(int id) {
        setNavigationIcon(id == 0 ? null : getContext().getDrawable(id));
    }

    public Drawable getNavigationIcon() {
        return back == null ? null : back.getDrawable();
    }

    public void setNavigationContentDescription(CharSequence text) {
        backText = text;
        if (back != null) {
            back.setContentDescription(text);
            back.setTooltipText(text);
        }
    }

    public void setNavigationContentDescription(int id) {
        setNavigationContentDescription(id == 0 ? null : getContext().getText(id));
    }

    public CharSequence getNavigationContentDescription() {
        return backText;
    }

    public void setNavigationOnClickListener(OnClickListener listener) {
        onBack = listener;
    }

    public void setLogo(Drawable drawable) {
        if (logo == null && drawable != null) {
            logo = new ImageView(getContext());
            addOwn(logo, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        }
        if (logo != null) {
            logo.setImageDrawable(drawable);
            logo.setVisibility(drawable == null ? GONE : VISIBLE);
        }
    }

    public void setLogo(int id) {
        setLogo(id == 0 ? null : getContext().getDrawable(id));
    }

    public Drawable getLogo() {
        return logo == null ? null : logo.getDrawable();
    }

    public void setLogoDescription(CharSequence text) {
        if (logo != null) {
            logo.setContentDescription(text);
        }
    }

    public void setLogoDescription(int id) {
        setLogoDescription(getContext().getText(id));
    }

    public CharSequence getLogoDescription() {
        return logo == null ? null : logo.getContentDescription();
    }

    // ---- Menu ----

    /** Shows the lines of another menu, such as the one of the activity. */
    public void useMenu(MenuList next) {
        if (menu != null) {
            menu.setWatcher(null);
        }
        menu = next;
        if (next != null) {
            next.setWatcher(this::refreshSoon);
        }
        refresh();
    }

    public Menu getMenu() {
        if (menu == null) {
            own = new MenuList(getContext());
            own.setListener(item -> onMenu != null && onMenu.onMenuItemClick(item));
            useMenu(own);
        }
        return menu;
    }

    public void inflateMenu(int id) {
        new MenuInflater(getContext()).inflate(id, getMenu());
    }

    public void setOnMenuItemClickListener(OnMenuItemClickListener listener) {
        onMenu = listener;
    }

    private void refreshSoon() {
        if (!isRefreshing) {
            isRefreshing = true;
            post(this::refresh);
            requestLayout();
        }
    }

    private static int most(int width) {
        return width > 600 ? 5 : width >= 500 ? 4 : width >= 360 ? 3 : 2;
    }

    /** Makes the buttons for the menu. Lines without room go into the list behind the last button. */
    private void refresh() {
        isRefreshing = false;
        if (buttons != null) {
            buttons.removeAllViews();
        }
        expanded = null;
        List<MenuLine> lines = menu == null ? new ArrayList<>() : menu.visible();
        if (lines.isEmpty()) {
            return;
        }
        if (buttons == null) {
            buttons = new LinearLayout(getContext());
            buttons.setGravity(Gravity.CENTER_VERTICAL);
            addOwn(buttons, LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
        }
        int room = most(getResources().getConfiguration().screenWidthDp);
        int rest = 0;
        for (MenuLine line : lines) {
            boolean isAlways = (line.how() & MenuItem.SHOW_AS_ACTION_ALWAYS) != 0;
            boolean canBe = (line.how() & MenuItem.SHOW_AS_ACTION_IF_ROOM) != 0;
            line.setButton(isAlways || canBe && room > 1);
            if (line.isButton()) {
                room--;
                buttons.addView(button(line));
                if (line.isActionViewExpanded()) {
                    expanded = line;
                }
            } else {
                rest++;
            }
        }
        if (rest > 0) {
            ImageButton more = new ImageButton(getContext(), null, android.R.attr.actionOverflowButtonStyle);
            more.setMinimumWidth(40);
            more.setMinimumHeight(48);
            more.setImageDrawable(moreIcon != null ? moreIcon : getContext().getDrawable(uno.R.drawable.look_more));
            more.setBackgroundResource(borderless());
            more.setTooltipText("More");
            more.setContentDescription("More");
            more.setOnClickListener(view -> showOverflowMenu());
            buttons.addView(more);
        }
        requestLayout();
    }

    private int borderless() {
        TypedArray values = getContext().obtainStyledAttributes(new int[] {
            android.R.attr.actionBarItemBackground});
        int id = values.getResourceId(0, 0);
        values.recycle();
        return id;
    }

    private View button(MenuLine line) {
        View custom = line.getActionView();
        boolean isHidden = (line.how() & MenuItem.SHOW_AS_ACTION_COLLAPSE_ACTION_VIEW) != 0 && !line
                .isActionViewExpanded();
        if (custom != null && !isHidden) {
            if (custom.getParent() instanceof ViewGroup) {
                ((ViewGroup) custom.getParent()).removeView(custom);
            }
            return custom;
        }
        View view;
        boolean showsText = line.getIcon() == null || (line.how() & MenuItem.SHOW_AS_ACTION_WITH_TEXT) != 0
                && getResources().getConfiguration().screenWidthDp >= 480;
        if (showsText) {
            TextView text = new TextView(getContext(), null, android.R.attr.actionButtonStyle);
            TypedArray values = getContext().obtainStyledAttributes(new int[] {
                android.R.attr.actionMenuTextAppearance, android.R.attr.actionMenuTextColor});
            if (values.getResourceId(0, 0) != 0) {
                text.setTextAppearance(values.getResourceId(0, 0));
            }
            if (values.getColorStateList(1) != null) {
                text.setTextColor(values.getColorStateList(1));
            }
            values.recycle();
            text.setText(line.getTitleCondensed());
            text.setCompoundDrawablesWithIntrinsicBounds(line.getIcon(), null, null, null);
            text.setCompoundDrawablePadding(8);
            view = text;
        } else {
            ImageButton image = new ImageButton(getContext(), null, android.R.attr.actionButtonStyle);
            image.setImageDrawable(line.getIcon());
            image.setTooltipText(line.getTooltipText() == null ? line.getTitle() : line.getTooltipText());
            view = image;
        }
        view.setId(line.getItemId());
        view.setContentDescription(line.getContentDescription() == null ? line.getTitle() : line
                .getContentDescription());
        view.setEnabled(line.isEnabled());
        view.setAlpha(line.isEnabled() ? 1 : 0.4f);
        view.setOnClickListener(clicked -> {
            if (line.hasSubMenu()) {
                popup = new MenuPopup(popupContext(), (MenuList) line.getSubMenu(), clicked);
                popup.showBelow();
            } else if (custom == null || !line.expandActionView()) {
                line.choose();
            }
        });
        return view;
    }

    private Context popupContext() {
        return popupTheme == 0 ? getContext() : new ContextThemeWrapper(getContext(), popupTheme);
    }

    public boolean showOverflowMenu() {
        if (isRefreshing) {
            refresh();
        }
        if (menu == null || buttons == null || isOverflowMenuShowing()) {
            return false;
        }
        boolean hasLines = false;
        for (MenuLine line : menu.visible()) {
            hasLines |= !line.isButton();
        }
        if (hasLines) {
            popup = new MenuPopup(popupContext(), menu, buttons);
            popup.setGravity(Gravity.END);
            popup.showBelow();
        }
        return hasLines;
    }

    public boolean hideOverflowMenu() {
        boolean isOpen = isOverflowMenuShowing();
        dismissPopupMenus();
        return isOpen;
    }

    public boolean isOverflowMenuShowing() {
        return popup != null && popup.isShowing();
    }

    public void dismissPopupMenus() {
        if (popup != null) {
            popup.close();
            popup = null;
        }
    }

    public void setOverflowIcon(Drawable icon) {
        moreIcon = icon;
        refreshSoon();
    }

    public Drawable getOverflowIcon() {
        return moreIcon;
    }

    public void setPopupTheme(int id) {
        popupTheme = id;
    }

    public int getPopupTheme() {
        return popupTheme;
    }

    public boolean hasExpandedActionView() {
        return expanded != null;
    }

    public void collapseActionView() {
        if (expanded != null) {
            expanded.collapseActionView();
        }
    }

    public void setCollapseIcon(Drawable icon) {
        collapseIcon = icon;
    }

    public void setCollapseIcon(int id) {
        setCollapseIcon(getContext().getDrawable(id));
    }

    public Drawable getCollapseIcon() {
        return collapseIcon;
    }

    public void setCollapseContentDescription(CharSequence text) {
        collapseText = text;
    }

    public void setCollapseContentDescription(int id) {
        setCollapseContentDescription(getContext().getText(id));
    }

    public CharSequence getCollapseContentDescription() {
        return collapseText;
    }

    // ---- Room at both ends ----

    public void setContentInsetsRelative(int start, int end) {
        insetStart = start;
        insetEnd = end;
        requestLayout();
    }

    public void setContentInsetsAbsolute(int left, int right) {
        boolean isTurned = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        setContentInsetsRelative(isTurned ? right : left, isTurned ? left : right);
    }

    public int getContentInsetStart() {
        return insetStart;
    }

    public int getContentInsetEnd() {
        return insetEnd;
    }

    public int getContentInsetLeft() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? insetEnd : insetStart;
    }

    public int getContentInsetRight() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? insetStart : insetEnd;
    }

    public void setContentInsetStartWithNavigation(int inset) {
        insetStartWithBack = inset;
        requestLayout();
    }

    public int getContentInsetStartWithNavigation() {
        return insetStartWithBack == UNSET ? insetStart : insetStartWithBack;
    }

    public void setContentInsetEndWithActions(int inset) {
        insetEndWithButtons = inset;
        requestLayout();
    }

    public int getContentInsetEndWithActions() {
        return insetEndWithButtons == UNSET ? insetEnd : insetEndWithButtons;
    }

    public int getCurrentContentInsetStart() {
        return isShown(back) ? Math.max(getContentInsetStartWithNavigation(), 0) : insetStart;
    }

    public int getCurrentContentInsetEnd() {
        return isShown(buttons) ? Math.max(getContentInsetEndWithActions(), 0) : insetEnd;
    }

    public int getCurrentContentInsetLeft() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getCurrentContentInsetEnd()
                : getCurrentContentInsetStart();
    }

    public int getCurrentContentInsetRight() {
        return getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getCurrentContentInsetStart()
                : getCurrentContentInsetEnd();
    }

    // ---- Size and places ----

    private static boolean isShown(View view) {
        return view != null && view.getVisibility() != GONE;
    }

    private List<View> others() {
        List<View> result = new ArrayList<>();
        for (int i = 0; i < getChildCount(); i++) {
            View child = getChildAt(i);
            if (child.getVisibility() != GONE && !((LayoutParams) child.getLayoutParams()).isOwn) {
                result.add(child);
            }
        }
        return result;
    }

    private int measureOwn(View view, int room, int heightSpec) {
        if (!isShown(view)) {
            return 0;
        }
        view.measure(MeasureSpec.makeMeasureSpec(Math.max(0, room), MeasureSpec.AT_MOST), getChildMeasureSpec(
                heightSpec, getPaddingTop() + getPaddingBottom(), LayoutParams.WRAP_CONTENT));
        return view.getMeasuredWidth();
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
        if (isRefreshing) {
            refresh();
        }
        int all = MeasureSpec.getSize(widthSpec);
        int used = getPaddingLeft() + getPaddingRight();
        int height = 0;
        int backWidth = measureOwn(back, all - used, heightSpec);
        used += Math.max(backWidth, getCurrentContentInsetStart());
        int buttonsWidth = measureOwn(buttons, all - used, heightSpec);
        used += Math.max(buttonsWidth, getCurrentContentInsetEnd());
        used += measureOwn(logo, all - used, heightSpec);
        for (View own : new View[] {back, buttons, logo}) {
            height = isShown(own) ? Math.max(height, own.getMeasuredHeight()) : height;
        }
        for (View child : others()) {
            measureChildWithMargins(child, widthSpec, used, heightSpec, getPaddingTop() + getPaddingBottom());
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            used += child.getMeasuredWidth() + params.leftMargin + params.rightMargin;
            height = Math.max(height, child.getMeasuredHeight() + params.topMargin + params.bottomMargin);
        }
        int beside = marginStart + marginEnd;
        int titleWidth = Math.max(measureOwn(titleView, all - used - beside, heightSpec), measureOwn(subtitleView, all
                - used - beside, heightSpec));
        int titleHeight = (isShown(titleView) ? titleView.getMeasuredHeight() : 0) + (isShown(subtitleView)
                ? subtitleView.getMeasuredHeight() : 0);
        if (titleHeight > 0) {
            height = Math.max(height, titleHeight + marginTop + marginBottom);
        }
        used += titleWidth == 0 ? 0 : titleWidth + beside;
        height += getPaddingTop() + getPaddingBottom();
        setMeasuredDimension(resolveSizeAndState(Math.max(used, getSuggestedMinimumWidth()), widthSpec, 0),
                resolveSizeAndState(Math.max(height, getSuggestedMinimumHeight()), heightSpec, 0));
    }

    /** Places a view that starts so far from the start of the bar. */
    private void place(View view, int from, int width, int y) {
        int x = getLayoutDirection() == LAYOUT_DIRECTION_RTL ? getWidth() - from - width : from;
        view.layout(x, y, x + width, y + view.getMeasuredHeight());
    }

    private int middle(View view) {
        int room = getHeight() - getPaddingTop() - getPaddingBottom();
        return getPaddingTop() + (room - view.getMeasuredHeight()) / 2;
    }

    @Override
    protected void onLayout(boolean isChanged, int left, int top, int right, int bottom) {
        boolean isTurned = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
        int start = isTurned ? getPaddingRight() : getPaddingLeft();
        int end = getWidth() - (isTurned ? getPaddingLeft() : getPaddingRight());
        int first = start + getCurrentContentInsetStart();
        int last = end - getCurrentContentInsetEnd();
        if (isShown(back)) {
            place(back, start, back.getMeasuredWidth(), middle(back));
            first = Math.max(first, start + back.getMeasuredWidth());
        }
        if (isShown(buttons)) {
            int width = buttons.getMeasuredWidth();
            place(buttons, end - width, width, middle(buttons));
            last = Math.min(last, end - width);
        }
        if (isShown(logo)) {
            place(logo, first, logo.getMeasuredWidth(), middle(logo));
            first += logo.getMeasuredWidth();
        }
        List<View> centered = new ArrayList<>();
        for (View child : others()) {
            LayoutParams params = (LayoutParams) child.getLayoutParams();
            int side = params.gravity & Gravity.RELATIVE_HORIZONTAL_GRAVITY_MASK;
            int before = isTurned ? params.rightMargin : params.leftMargin;
            int after = isTurned ? params.leftMargin : params.rightMargin;
            int width = child.getMeasuredWidth();
            if (side == Gravity.CENTER_HORIZONTAL) {
                centered.add(child);
            } else if (side == Gravity.END || side == (isTurned ? Gravity.LEFT : Gravity.RIGHT)) {
                place(child, last - after - width, width, across(child, params));
                last -= before + width + after;
            } else {
                place(child, first + before, width, across(child, params));
                first += before + width + after;
            }
        }
        for (View child : centered) {
            int width = child.getMeasuredWidth();
            int from = Math.max(first, Math.min((getWidth() - width) / 2, last - width));
            place(child, from, width, across(child, (LayoutParams) child.getLayoutParams()));
        }
        boolean hasTitle = isShown(titleView);
        boolean hasSubtitle = isShown(subtitleView);
        int titleHeight = hasTitle ? titleView.getMeasuredHeight() : 0;
        int high = titleHeight + (hasSubtitle ? subtitleView.getMeasuredHeight() : 0);
        int room = getHeight() - getPaddingTop() - getPaddingBottom();
        int side = gravity & Gravity.VERTICAL_GRAVITY_MASK;
        int y = getPaddingTop() + (side == Gravity.TOP ? marginTop : side == Gravity.BOTTOM ? room - high
                - marginBottom : (room - high) / 2);
        if (hasTitle) {
            place(titleView, first + marginStart, titleView.getMeasuredWidth(), y);
        }
        if (hasSubtitle) {
            place(subtitleView, first + marginStart, subtitleView.getMeasuredWidth(), y + titleHeight);
        }
    }

    private int across(View child, LayoutParams params) {
        switch (params.gravity & Gravity.VERTICAL_GRAVITY_MASK) {
            case Gravity.TOP:
                return getPaddingTop() + params.topMargin;
            case Gravity.BOTTOM:
                return getHeight() - getPaddingBottom() - params.bottomMargin - child.getMeasuredHeight();
            default:
                return middle(child) + (params.topMargin - params.bottomMargin) / 2;
        }
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        super.onTouchEvent(event);
        return true;
    }

    @Override
    protected void onDetachedFromWindow() {
        super.onDetachedFromWindow();
        dismissPopupMenus();
    }

    @Override
    protected LayoutParams generateDefaultLayoutParams() {
        return new LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }

    @Override
    public LayoutParams generateLayoutParams(AttributeSet attributes) {
        return new LayoutParams(getContext(), attributes);
    }

    @Override
    protected LayoutParams generateLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams ? new LayoutParams((LayoutParams) params) : params
                instanceof ActionBar.LayoutParams ? new LayoutParams((ActionBar.LayoutParams) params) : params
                instanceof MarginLayoutParams ? new LayoutParams((MarginLayoutParams) params) : new LayoutParams(
                params);
    }

    @Override
    protected boolean checkLayoutParams(ViewGroup.LayoutParams params) {
        return params instanceof LayoutParams;
    }
}
