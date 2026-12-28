package android.view.accessibility;

import android.graphics.Rect;
import android.os.Bundle;
import android.view.View;
import java.util.ArrayList;
import java.util.List;

/** Describes a view for programs that read the screen aloud. There are none yet, so nobody asks for it. */
public class AccessibilityNodeInfo {
    public static final int ACTION_ACCESSIBILITY_FOCUS = 64;
    public static final String ACTION_ARGUMENT_COLUMN_INT = "android.view.accessibility.action.ARGUMENT_COLUMN_INT";
    public static final String ACTION_ARGUMENT_DIRECTION_INT = "android.view.accessibility.action.ARGUMENT_DIRECTION_INT";
    public static final String ACTION_ARGUMENT_EXTEND_SELECTION_BOOLEAN = "ACTION_ARGUMENT_EXTEND_SELECTION_BOOLEAN";
    public static final String ACTION_ARGUMENT_HTML_ELEMENT_STRING = "ACTION_ARGUMENT_HTML_ELEMENT_STRING";
    public static final String ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT = "ACTION_ARGUMENT_MOVEMENT_GRANULARITY_INT";
    public static final String ACTION_ARGUMENT_MOVE_WINDOW_X = "ACTION_ARGUMENT_MOVE_WINDOW_X";
    public static final String ACTION_ARGUMENT_MOVE_WINDOW_Y = "ACTION_ARGUMENT_MOVE_WINDOW_Y";
    public static final String ACTION_ARGUMENT_PRESS_AND_HOLD_DURATION_MILLIS_INT = "android.view.accessibility.action.ARGUMENT_PRESS_AND_HOLD_DURATION_MILLIS_INT";
    public static final String ACTION_ARGUMENT_PROGRESS_VALUE = "android.view.accessibility.action.ARGUMENT_PROGRESS_VALUE";
    public static final String ACTION_ARGUMENT_ROW_INT = "android.view.accessibility.action.ARGUMENT_ROW_INT";
    public static final String ACTION_ARGUMENT_SCROLL_AMOUNT_FLOAT = "android.view.accessibility.action.ARGUMENT_SCROLL_AMOUNT_FLOAT";
    public static final String ACTION_ARGUMENT_SELECTION_END_INT = "ACTION_ARGUMENT_SELECTION_END_INT";
    public static final String ACTION_ARGUMENT_SELECTION_PARCELABLE = "android.view.accessibility.action.ARGUMENT_SELECTION_PARCELABLE";
    public static final String ACTION_ARGUMENT_SELECTION_START_INT = "ACTION_ARGUMENT_SELECTION_START_INT";
    public static final String ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE = "ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE";
    public static final int ACTION_CLEAR_ACCESSIBILITY_FOCUS = 128;
    public static final int ACTION_CLEAR_FOCUS = 2;
    public static final int ACTION_CLEAR_SELECTION = 8;
    public static final int ACTION_CLICK = 16;
    public static final int ACTION_COLLAPSE = 524288;
    public static final int ACTION_COPY = 16384;
    public static final int ACTION_CUT = 65536;
    public static final int ACTION_DISMISS = 1048576;
    public static final int ACTION_EXPAND = 262144;
    public static final int ACTION_FOCUS = 1;
    public static final int ACTION_LONG_CLICK = 32;
    public static final int ACTION_NEXT_AT_MOVEMENT_GRANULARITY = 256;
    public static final int ACTION_NEXT_HTML_ELEMENT = 1024;
    public static final int ACTION_PASTE = 32768;
    public static final int ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY = 512;
    public static final int ACTION_PREVIOUS_HTML_ELEMENT = 2048;
    public static final int ACTION_SCROLL_BACKWARD = 8192;
    public static final int ACTION_SCROLL_FORWARD = 4096;
    public static final int ACTION_SELECT = 4;
    public static final int ACTION_SET_SELECTION = 131072;
    public static final int ACTION_SET_TEXT = 2097152;
    public static final int CHECKED_STATE_FALSE = 0;
    public static final int CHECKED_STATE_PARTIAL = 2;
    public static final int CHECKED_STATE_TRUE = 1;
    public static final int EXPANDED_STATE_COLLAPSED = 1;
    public static final int EXPANDED_STATE_FULL = 3;
    public static final int EXPANDED_STATE_PARTIAL = 2;
    public static final int EXPANDED_STATE_UNDEFINED = 0;
    public static final String EXTRA_DATA_RENDERING_INFO_KEY = "android.view.accessibility.extra.DATA_RENDERING_INFO_KEY";
    public static final String EXTRA_DATA_REQUEST_LAYOUT_BASED_ACTIONS_KEY = "android.view.accessibility.extra.DATA_REQUEST_LAYOUT_BASED_ACTIONS_KEY";
    public static final String EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_LENGTH = "android.view.accessibility.extra.DATA_TEXT_CHARACTER_LOCATION_ARG_LENGTH";
    public static final int EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_MAX_LENGTH = 20000;
    public static final String EXTRA_DATA_TEXT_CHARACTER_LOCATION_ARG_START_INDEX = "android.view.accessibility.extra.DATA_TEXT_CHARACTER_LOCATION_ARG_START_INDEX";
    public static final String EXTRA_DATA_TEXT_CHARACTER_LOCATION_IN_WINDOW_KEY = "android.view.accessibility.extra.DATA_TEXT_CHARACTER_LOCATION_IN_WINDOW_KEY";
    public static final String EXTRA_DATA_TEXT_CHARACTER_LOCATION_KEY = "android.view.accessibility.extra.DATA_TEXT_CHARACTER_LOCATION_KEY";
    public static final int FLAG_PREFETCH_ANCESTORS = 1;
    public static final int FLAG_PREFETCH_DESCENDANTS_BREADTH_FIRST = 16;
    public static final int FLAG_PREFETCH_DESCENDANTS_DEPTH_FIRST = 8;
    public static final int FLAG_PREFETCH_DESCENDANTS_HYBRID = 4;
    public static final int FLAG_PREFETCH_SIBLINGS = 2;
    public static final int FLAG_PREFETCH_UNINTERRUPTIBLE = 32;
    public static final int FOCUS_ACCESSIBILITY = 2;
    public static final int FOCUS_INPUT = 1;
    public static final int MAX_NUMBER_OF_PREFETCHED_NODES = 50;
    public static final int MOVEMENT_GRANULARITY_CHARACTER = 1;
    public static final int MOVEMENT_GRANULARITY_LINE = 4;
    public static final int MOVEMENT_GRANULARITY_PAGE = 16;
    public static final int MOVEMENT_GRANULARITY_PARAGRAPH = 8;
    public static final int MOVEMENT_GRANULARITY_WORD = 2;

    /** Something that can be done with a view. */
    public static final class AccessibilityAction {
        public static final AccessibilityAction ACTION_ACCESSIBILITY_FOCUS = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null);
        public static final AccessibilityAction ACTION_CLEAR_ACCESSIBILITY_FOCUS = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_CLEAR_ACCESSIBILITY_FOCUS, null);
        public static final AccessibilityAction ACTION_CLEAR_FOCUS = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_CLEAR_FOCUS, null);
        public static final AccessibilityAction ACTION_CLEAR_SELECTION = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_CLEAR_SELECTION, null);
        public static final AccessibilityAction ACTION_CLICK = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_CLICK, null);
        public static final AccessibilityAction ACTION_COLLAPSE = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_COLLAPSE, null);
        public static final AccessibilityAction ACTION_CONTEXT_CLICK = new AccessibilityAction(
                android.R.id.accessibilityActionContextClick, null);
        public static final AccessibilityAction ACTION_COPY = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_COPY, null);
        public static final AccessibilityAction ACTION_CUT = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_CUT, null);
        public static final AccessibilityAction ACTION_DISMISS = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_DISMISS, null);
        public static final AccessibilityAction ACTION_DRAG_CANCEL = new AccessibilityAction(
                android.R.id.accessibilityActionDragCancel, null);
        public static final AccessibilityAction ACTION_DRAG_DROP = new AccessibilityAction(
                android.R.id.accessibilityActionDragDrop, null);
        public static final AccessibilityAction ACTION_DRAG_START = new AccessibilityAction(
                android.R.id.accessibilityActionDragStart, null);
        public static final AccessibilityAction ACTION_EXPAND = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_EXPAND, null);
        public static final AccessibilityAction ACTION_FOCUS = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_FOCUS, null);
        public static final AccessibilityAction ACTION_HIDE_TOOLTIP = new AccessibilityAction(
                android.R.id.accessibilityActionHideTooltip, null);
        public static final AccessibilityAction ACTION_IME_ENTER = new AccessibilityAction(
                android.R.id.accessibilityActionImeEnter, null);
        public static final AccessibilityAction ACTION_LONG_CLICK = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_LONG_CLICK, null);
        public static final AccessibilityAction ACTION_MOVE_WINDOW = new AccessibilityAction(
                android.R.id.accessibilityActionMoveWindow, null);
        public static final AccessibilityAction ACTION_NEXT_AT_MOVEMENT_GRANULARITY = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_NEXT_AT_MOVEMENT_GRANULARITY, null);
        public static final AccessibilityAction ACTION_NEXT_HTML_ELEMENT = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_NEXT_HTML_ELEMENT, null);
        public static final AccessibilityAction ACTION_PAGE_DOWN = new AccessibilityAction(
                android.R.id.accessibilityActionPageDown, null);
        public static final AccessibilityAction ACTION_PAGE_LEFT = new AccessibilityAction(
                android.R.id.accessibilityActionPageLeft, null);
        public static final AccessibilityAction ACTION_PAGE_RIGHT = new AccessibilityAction(
                android.R.id.accessibilityActionPageRight, null);
        public static final AccessibilityAction ACTION_PAGE_UP = new AccessibilityAction(
                android.R.id.accessibilityActionPageUp, null);
        public static final AccessibilityAction ACTION_PASTE = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_PASTE, null);
        public static final AccessibilityAction ACTION_PRESS_AND_HOLD = new AccessibilityAction(
                android.R.id.accessibilityActionPressAndHold, null);
        public static final AccessibilityAction ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_PREVIOUS_AT_MOVEMENT_GRANULARITY, null);
        public static final AccessibilityAction ACTION_PREVIOUS_HTML_ELEMENT = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_PREVIOUS_HTML_ELEMENT, null);
        public static final AccessibilityAction ACTION_SCROLL_BACKWARD = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD, null);
        public static final AccessibilityAction ACTION_SCROLL_DOWN = new AccessibilityAction(
                android.R.id.accessibilityActionScrollDown, null);
        public static final AccessibilityAction ACTION_SCROLL_FORWARD = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_SCROLL_FORWARD, null);
        public static final AccessibilityAction ACTION_SCROLL_IN_DIRECTION = new AccessibilityAction(
                android.R.id.accessibilityActionScrollInDirection, null);
        public static final AccessibilityAction ACTION_SCROLL_LEFT = new AccessibilityAction(
                android.R.id.accessibilityActionScrollLeft, null);
        public static final AccessibilityAction ACTION_SCROLL_RIGHT = new AccessibilityAction(
                android.R.id.accessibilityActionScrollRight, null);
        public static final AccessibilityAction ACTION_SCROLL_TO_POSITION = new AccessibilityAction(
                android.R.id.accessibilityActionScrollToPosition, null);
        public static final AccessibilityAction ACTION_SCROLL_UP = new AccessibilityAction(
                android.R.id.accessibilityActionScrollUp, null);
        public static final AccessibilityAction ACTION_SELECT = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_SELECT, null);
        public static final AccessibilityAction ACTION_SET_EXTENDED_SELECTION = new AccessibilityAction(
                android.R.id.accessibilityActionSetExtendedSelection, null);
        public static final AccessibilityAction ACTION_SET_PROGRESS = new AccessibilityAction(
                android.R.id.accessibilityActionSetProgress, null);
        public static final AccessibilityAction ACTION_SET_SELECTION = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_SET_SELECTION, null);
        public static final AccessibilityAction ACTION_SET_TEXT = new AccessibilityAction(
                AccessibilityNodeInfo.ACTION_SET_TEXT, null);
        public static final AccessibilityAction ACTION_SHOW_ON_SCREEN = new AccessibilityAction(
                android.R.id.accessibilityActionShowOnScreen, null);
        public static final AccessibilityAction ACTION_SHOW_TEXT_SUGGESTIONS = new AccessibilityAction(
                android.R.id.accessibilityActionShowTextSuggestions, null);
        public static final AccessibilityAction ACTION_SHOW_TOOLTIP = new AccessibilityAction(
                android.R.id.accessibilityActionShowTooltip, null);
        private final int id;
        private final CharSequence label;

        public AccessibilityAction(int id, CharSequence label) {
            this.id = id;
            this.label = label;
        }

        public int getId() {
            return id;
        }

        public CharSequence getLabel() {
            return label;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof AccessibilityAction && ((AccessibilityAction) other).id == id;
        }

        @Override
        public int hashCode() {
            return id;
        }
    }

    /** How many rows and columns a list has. */
    public static final class CollectionInfo {
        public static final int SELECTION_MODE_MULTIPLE = 2;
        public static final int SELECTION_MODE_NONE = 0;
        public static final int SELECTION_MODE_SINGLE = 1;
        public static final int UNDEFINED = -1;
        private final int rows;
        private final int columns;
        private final boolean isTree;
        private final int mode;

        public CollectionInfo(int rows, int columns, boolean isTree) {
            this(rows, columns, isTree, SELECTION_MODE_NONE);
        }

        public CollectionInfo(int rows, int columns, boolean isTree, int mode) {
            this.rows = rows;
            this.columns = columns;
            this.isTree = isTree;
            this.mode = mode;
        }

        public static CollectionInfo obtain(int rows, int columns, boolean isTree) {
            return new CollectionInfo(rows, columns, isTree);
        }

        public static CollectionInfo obtain(int rows, int columns, boolean isTree, int mode) {
            return new CollectionInfo(rows, columns, isTree, mode);
        }

        public int getRowCount() {
            return rows;
        }

        public int getColumnCount() {
            return columns;
        }

        public boolean isHierarchical() {
            return isTree;
        }

        public int getSelectionMode() {
            return mode;
        }
    }

    /** Where in a list a view is. */
    public static final class CollectionItemInfo {
        private final int row;
        private final int rows;
        private final int column;
        private final int columns;
        private final boolean isHeading;
        private final boolean isSelected;

        public CollectionItemInfo(int row, int rows, int column, int columns, boolean isHeading) {
            this(row, rows, column, columns, isHeading, false);
        }

        public CollectionItemInfo(int row, int rows, int column, int columns, boolean isHeading,
                boolean isSelected) {
            this.row = row;
            this.rows = rows;
            this.column = column;
            this.columns = columns;
            this.isHeading = isHeading;
            this.isSelected = isSelected;
        }

        public static CollectionItemInfo obtain(int row, int rows, int column, int columns, boolean isHeading) {
            return new CollectionItemInfo(row, rows, column, columns, isHeading);
        }

        public static CollectionItemInfo obtain(int row, int rows, int column, int columns, boolean isHeading,
                boolean isSelected) {
            return new CollectionItemInfo(row, rows, column, columns, isHeading, isSelected);
        }

        public int getRowIndex() {
            return row;
        }

        public int getRowSpan() {
            return rows;
        }

        public int getColumnIndex() {
            return column;
        }

        public int getColumnSpan() {
            return columns;
        }

        public boolean isHeading() {
            return isHeading;
        }

        public boolean isSelected() {
            return isSelected;
        }
    }

    /** The value of a slider. */
    public static final class RangeInfo {
        public static final int RANGE_TYPE_FLOAT = 1;
        public static final int RANGE_TYPE_INDETERMINATE = 3;
        public static final int RANGE_TYPE_INT = 0;
        public static final int RANGE_TYPE_PERCENT = 2;
        private final int type;
        private final float least;
        private final float most;
        private final float now;

        public RangeInfo(int type, float least, float most, float now) {
            this.type = type;
            this.least = least;
            this.most = most;
            this.now = now;
        }

        public static RangeInfo obtain(int type, float least, float most, float now) {
            return new RangeInfo(type, least, most, now);
        }

        public int getType() {
            return type;
        }

        public float getMin() {
            return least;
        }

        public float getMax() {
            return most;
        }

        public float getCurrent() {
            return now;
        }
    }

    private boolean accessibilityDataSensitive;
    private boolean accessibilityFocused;
    private boolean canOpenPopup;
    private boolean checkable;
    private CharSequence className;
    private boolean clickable;
    private CollectionInfo collectionInfo;
    private CollectionItemInfo collectionItemInfo;
    private CharSequence containerTitle;
    private CharSequence contentDescription;
    private boolean contentInvalid;
    private boolean contextClickable;
    private boolean dismissable;
    private int drawingOrder;
    private boolean editable;
    private boolean enabled;
    private CharSequence error;
    private int expandedState;
    private boolean fieldRequired;
    private boolean focusable;
    private boolean focused;
    private boolean granularScrollingSupported;
    private boolean heading;
    private CharSequence hintText;
    private boolean importantForAccessibility;
    private int inputType;
    private int liveRegion;
    private boolean longClickable;
    private int maxTextLength;
    private int movementGranularities;
    private boolean multiLine;
    private CharSequence packageName;
    private CharSequence paneTitle;
    private boolean password;
    private RangeInfo rangeInfo;
    private boolean requestInitialAccessibilityFocus;
    private boolean screenReaderFocusable;
    private boolean scrollable;
    private boolean selected;
    private boolean showingHintText;
    private CharSequence stateDescription;
    private CharSequence supplementalDescription;
    private CharSequence text;
    private boolean textEntryKey;
    private boolean textSelectable;
    private CharSequence tooltipText;
    private String uniqueId;
    private String viewIdResourceName;
    private boolean visibleToUser;
    private boolean isChecked;
    private final List<AccessibilityAction> actions = new ArrayList<>();
    private final Rect inParent = new Rect();
    private final Rect onScreen = new Rect();
    private final Bundle extras = new Bundle();
    private int children;

    public AccessibilityNodeInfo() {
    }

    public AccessibilityNodeInfo(View source) {
    }

    public AccessibilityNodeInfo(View source, int part) {
    }

    public AccessibilityNodeInfo(AccessibilityNodeInfo other) {
    }

    public static AccessibilityNodeInfo obtain() {
        return new AccessibilityNodeInfo();
    }

    public static AccessibilityNodeInfo obtain(View source) {
        return new AccessibilityNodeInfo();
    }

    public static AccessibilityNodeInfo obtain(View source, int part) {
        return new AccessibilityNodeInfo();
    }

    public static AccessibilityNodeInfo obtain(AccessibilityNodeInfo other) {
        return new AccessibilityNodeInfo();
    }

    public void recycle() {
    }

    public boolean refresh() {
        return false;
    }

    public Bundle getExtras() {
        return extras;
    }

    public boolean isChecked() {
        return isChecked;
    }

    public void setChecked(boolean isChecked) {
        this.isChecked = isChecked;
    }

    // ---- Actions ----

    public void addAction(AccessibilityAction action) {
        actions.remove(action);
        actions.add(action);
    }

    public void addAction(int id) {
        addAction(new AccessibilityAction(id, null));
    }

    public boolean removeAction(AccessibilityAction action) {
        return actions.remove(action);
    }

    public void removeAction(int id) {
        removeAction(new AccessibilityAction(id, null));
    }

    public List<AccessibilityAction> getActionList() {
        return actions;
    }

    public int getActions() {
        int all = 0;
        for (AccessibilityAction action : actions) {
            all |= Integer.bitCount(action.id) == 1 ? action.id : 0;
        }
        return all;
    }

    public boolean performAction(int id) {
        return false;
    }

    public boolean performAction(int id, Bundle more) {
        return false;
    }

    // ---- Places and relations ----

    public void setBoundsInParent(Rect place) {
        inParent.set(place);
    }

    public void getBoundsInParent(Rect result) {
        result.set(inParent);
    }

    public void setBoundsInScreen(Rect place) {
        onScreen.set(place);
    }

    public void getBoundsInScreen(Rect result) {
        result.set(onScreen);
    }

    public void addChild(View child) {
        children++;
    }

    public void addChild(View root, int part) {
        children++;
    }

    public boolean removeChild(View child) {
        return false;
    }

    public int getChildCount() {
        return children;
    }

    public AccessibilityNodeInfo getChild(int index) {
        return null;
    }

    public AccessibilityNodeInfo getParent() {
        return null;
    }

    public void setParent(View parent) {
    }

    public void setParent(View root, int part) {
    }

    public void setSource(View source) {
    }

    public void setSource(View root, int part) {
    }

    public void setLabelFor(View view) {
    }

    public void setLabelFor(View root, int part) {
    }

    public void setLabeledBy(View view) {
    }

    public void setLabeledBy(View root, int part) {
    }

    public void setTraversalBefore(View view) {
    }

    public void setTraversalBefore(View root, int part) {
    }

    public void setTraversalAfter(View view) {
    }

    public void setTraversalAfter(View root, int part) {
    }

    public void setTextSelection(int start, int end) {
    }

    public void setQueryFromAppProcessEnabled(View view, boolean isOn) {
    }

    // ---- What the view says about itself ----

    public void setAccessibilityDataSensitive(boolean value) {
        accessibilityDataSensitive = value;
    }

    public boolean isAccessibilityDataSensitive() {
        return accessibilityDataSensitive;
    }

    public void setAccessibilityFocused(boolean value) {
        accessibilityFocused = value;
    }

    public boolean isAccessibilityFocused() {
        return accessibilityFocused;
    }

    public void setCanOpenPopup(boolean value) {
        canOpenPopup = value;
    }

    public boolean canOpenPopup() {
        return canOpenPopup;
    }

    public void setCheckable(boolean value) {
        checkable = value;
    }

    public boolean isCheckable() {
        return checkable;
    }

    public void setClassName(CharSequence value) {
        className = value;
    }

    public CharSequence getClassName() {
        return className;
    }

    public void setClickable(boolean value) {
        clickable = value;
    }

    public boolean isClickable() {
        return clickable;
    }

    public void setCollectionInfo(CollectionInfo value) {
        collectionInfo = value;
    }

    public CollectionInfo getCollectionInfo() {
        return collectionInfo;
    }

    public void setCollectionItemInfo(CollectionItemInfo value) {
        collectionItemInfo = value;
    }

    public CollectionItemInfo getCollectionItemInfo() {
        return collectionItemInfo;
    }

    public void setContainerTitle(CharSequence value) {
        containerTitle = value;
    }

    public CharSequence getContainerTitle() {
        return containerTitle;
    }

    public void setContentDescription(CharSequence value) {
        contentDescription = value;
    }

    public CharSequence getContentDescription() {
        return contentDescription;
    }

    public void setContentInvalid(boolean value) {
        contentInvalid = value;
    }

    public boolean isContentInvalid() {
        return contentInvalid;
    }

    public void setContextClickable(boolean value) {
        contextClickable = value;
    }

    public boolean isContextClickable() {
        return contextClickable;
    }

    public void setDismissable(boolean value) {
        dismissable = value;
    }

    public boolean isDismissable() {
        return dismissable;
    }

    public void setDrawingOrder(int value) {
        drawingOrder = value;
    }

    public int getDrawingOrder() {
        return drawingOrder;
    }

    public void setEditable(boolean value) {
        editable = value;
    }

    public boolean isEditable() {
        return editable;
    }

    public void setEnabled(boolean value) {
        enabled = value;
    }

    public boolean isEnabled() {
        return enabled;
    }

    public void setError(CharSequence value) {
        error = value;
    }

    public CharSequence getError() {
        return error;
    }

    public void setExpandedState(int value) {
        expandedState = value;
    }

    public int getExpandedState() {
        return expandedState;
    }

    public void setFieldRequired(boolean value) {
        fieldRequired = value;
    }

    public boolean isFieldRequired() {
        return fieldRequired;
    }

    public void setFocusable(boolean value) {
        focusable = value;
    }

    public boolean isFocusable() {
        return focusable;
    }

    public void setFocused(boolean value) {
        focused = value;
    }

    public boolean isFocused() {
        return focused;
    }

    public void setGranularScrollingSupported(boolean value) {
        granularScrollingSupported = value;
    }

    public boolean isGranularScrollingSupported() {
        return granularScrollingSupported;
    }

    public void setHeading(boolean value) {
        heading = value;
    }

    public boolean isHeading() {
        return heading;
    }

    public void setHintText(CharSequence value) {
        hintText = value;
    }

    public CharSequence getHintText() {
        return hintText;
    }

    public void setImportantForAccessibility(boolean value) {
        importantForAccessibility = value;
    }

    public boolean isImportantForAccessibility() {
        return importantForAccessibility;
    }

    public void setInputType(int value) {
        inputType = value;
    }

    public int getInputType() {
        return inputType;
    }

    public void setLiveRegion(int value) {
        liveRegion = value;
    }

    public int getLiveRegion() {
        return liveRegion;
    }

    public void setLongClickable(boolean value) {
        longClickable = value;
    }

    public boolean isLongClickable() {
        return longClickable;
    }

    public void setMaxTextLength(int value) {
        maxTextLength = value;
    }

    public int getMaxTextLength() {
        return maxTextLength;
    }

    public void setMovementGranularities(int value) {
        movementGranularities = value;
    }

    public int getMovementGranularities() {
        return movementGranularities;
    }

    public void setMultiLine(boolean value) {
        multiLine = value;
    }

    public boolean isMultiLine() {
        return multiLine;
    }

    public void setPackageName(CharSequence value) {
        packageName = value;
    }

    public CharSequence getPackageName() {
        return packageName;
    }

    public void setPaneTitle(CharSequence value) {
        paneTitle = value;
    }

    public CharSequence getPaneTitle() {
        return paneTitle;
    }

    public void setPassword(boolean value) {
        password = value;
    }

    public boolean isPassword() {
        return password;
    }

    public void setRangeInfo(RangeInfo value) {
        rangeInfo = value;
    }

    public RangeInfo getRangeInfo() {
        return rangeInfo;
    }

    public void setRequestInitialAccessibilityFocus(boolean value) {
        requestInitialAccessibilityFocus = value;
    }

    public boolean hasRequestInitialAccessibilityFocus() {
        return requestInitialAccessibilityFocus;
    }

    public void setScreenReaderFocusable(boolean value) {
        screenReaderFocusable = value;
    }

    public boolean isScreenReaderFocusable() {
        return screenReaderFocusable;
    }

    public void setScrollable(boolean value) {
        scrollable = value;
    }

    public boolean isScrollable() {
        return scrollable;
    }

    public void setSelected(boolean value) {
        selected = value;
    }

    public boolean isSelected() {
        return selected;
    }

    public void setShowingHintText(boolean value) {
        showingHintText = value;
    }

    public boolean isShowingHintText() {
        return showingHintText;
    }

    public void setStateDescription(CharSequence value) {
        stateDescription = value;
    }

    public CharSequence getStateDescription() {
        return stateDescription;
    }

    public void setSupplementalDescription(CharSequence value) {
        supplementalDescription = value;
    }

    public CharSequence getSupplementalDescription() {
        return supplementalDescription;
    }

    public void setText(CharSequence value) {
        text = value;
    }

    public CharSequence getText() {
        return text;
    }

    public void setTextEntryKey(boolean value) {
        textEntryKey = value;
    }

    public boolean isTextEntryKey() {
        return textEntryKey;
    }

    public void setTextSelectable(boolean value) {
        textSelectable = value;
    }

    public boolean isTextSelectable() {
        return textSelectable;
    }

    public void setTooltipText(CharSequence value) {
        tooltipText = value;
    }

    public CharSequence getTooltipText() {
        return tooltipText;
    }

    public void setUniqueId(String value) {
        uniqueId = value;
    }

    public String getUniqueId() {
        return uniqueId;
    }

    public void setViewIdResourceName(String value) {
        viewIdResourceName = value;
    }

    public String getViewIdResourceName() {
        return viewIdResourceName;
    }

    public void setVisibleToUser(boolean value) {
        visibleToUser = value;
    }

    public boolean isVisibleToUser() {
        return visibleToUser;
    }
}
