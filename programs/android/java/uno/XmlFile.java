package uno;

import android.content.res.XmlResourceParser;
import android.util.TypedValue;
import org.xmlpull.v1.XmlPullParserException;

/** Goes through an XML file that was packed with an app. */
public final class XmlFile implements XmlResourceParser {
    private final int[] events;
    private final String[] texts;
    /** Where the current event is, or -1 before the first one. */
    private int place = -1;
    private int next;
    private int type = START_DOCUMENT;
    private int depth;
    private final String name;

    private XmlFile(int[] events, String[] texts, String name) {
        this.events = events;
        this.texts = texts;
        this.name = name;
    }

    private static final java.util.HashMap<String, XmlFile> KNOWN = new java.util.HashMap<>();

    /** Opens a file, or returns nothing if there is none. */
    public static XmlFile open(int source, String name) {
        String key = source + name;
        XmlFile known;
        synchronized (KNOWN) {
            known = KNOWN.get(key);
        }
        if (known == null) {
            Object[] parts = Packed.xml(source, name);
            if (parts == null) {
                return null;
            }
            known = new XmlFile((int[]) parts[0], (String[]) parts[1], name);
            synchronized (KNOWN) {
                KNOWN.put(key, known);
            }
        }
        return new XmlFile(known.events, known.texts, name);
    }

    public int[] events() {
        return events;
    }

    /** Where the element is in the events. Only right after its start. */
    public int place() {
        return type == START_TAG ? place : -1;
    }

    public String text(int number) {
        return number < 0 ? null : texts[number];
    }

    /** The number of the attribute that sets the style, or -1. */
    public int styleAttribute() {
        for (int i = 0; i < getAttributeCount(); i++) {
            if (field(i, 2) == 0 && field(i, 0) < 0 && "style".equals(text(field(i, 1)))) {
                return i;
            }
        }
        return -1;
    }

    /** 0 space, 1 name, 2 resource, 3 text, 4 kind, 5 value. */
    private int field(int attribute, int field) {
        if (attribute < 0 || attribute >= getAttributeCount()) {
            throw new IndexOutOfBoundsException(String.valueOf(attribute));
        }
        return events[place + 4 + 6 * attribute + field];
    }

    @Override
    public int next() throws XmlPullParserException {
        if (type == END_TAG) {
            depth--;
        }
        if (next >= events.length) {
            type = END_DOCUMENT;
            return type;
        }
        place = next;
        switch (events[place]) {
            case 1:
                type = START_TAG;
                depth++;
                next = place + 4 + 6 * events[place + 3];
                break;
            case 2:
                type = END_TAG;
                next = place + 3;
                break;
            default:
                type = TEXT;
                next = place + 3;
        }
        return type;
    }

    @Override
    public int nextToken() throws XmlPullParserException {
        return next();
    }

    @Override
    public int nextTag() throws XmlPullParserException {
        int event = next();
        if (event == TEXT && isWhitespace()) {
            event = next();
        }
        if (event != START_TAG && event != END_TAG) {
            throw new XmlPullParserException("expected start or end tag", this, null);
        }
        return event;
    }

    @Override
    public String nextText() throws XmlPullParserException {
        if (type != START_TAG) {
            throw new XmlPullParserException("parser must be on START_TAG to read next text", this, null);
        }
        int event = next();
        if (event == END_TAG) {
            return "";
        }
        String text = getText();
        next();
        return text;
    }

    @Override
    public void require(int type, String space, String name) throws XmlPullParserException {
        if (type != this.type || name != null && !name.equals(getName())) {
            throw new XmlPullParserException("expected " + name, this, null);
        }
    }

    @Override
    public int getEventType() {
        return type;
    }

    @Override
    public int getDepth() {
        return depth;
    }

    @Override
    public int getLineNumber() {
        return place < 0 ? -1 : events[place + 1];
    }

    @Override
    public int getColumnNumber() {
        return -1;
    }

    @Override
    public String getPositionDescription() {
        return name + " line #" + getLineNumber();
    }

    @Override
    public boolean isWhitespace() {
        return type == TEXT && getText().trim().isEmpty();
    }

    @Override
    public String getText() {
        return type == TEXT ? text(events[place + 2]) : null;
    }

    @Override
    public String getNamespace() {
        return "";
    }

    @Override
    public String getPrefix() {
        return null;
    }

    @Override
    public String getName() {
        return type == START_TAG || type == END_TAG ? text(events[place + 2]) : null;
    }

    @Override
    public boolean isEmptyElementTag() {
        return next < events.length && events[next] == 2;
    }

    @Override
    public void setFeature(String name, boolean isOn) {
    }

    @Override
    public boolean getFeature(String name) {
        return FEATURE_PROCESS_NAMESPACES.equals(name);
    }

    @Override
    public void setInput(java.io.Reader reader) throws XmlPullParserException {
        throw new XmlPullParserException("setInput() not supported");
    }

    @Override
    public void setInput(java.io.InputStream stream, String encoding) throws XmlPullParserException {
        throw new XmlPullParserException("setInput() not supported");
    }

    @Override
    public void close() {
    }

    // Attributes.

    @Override
    public int getAttributeCount() {
        return type == START_TAG ? events[place + 3] : -1;
    }

    @Override
    public String getAttributeNamespace(int index) {
        String space = text(field(index, 0));
        return space == null ? "" : space;
    }

    @Override
    public String getAttributePrefix(int index) {
        return null;
    }

    @Override
    public String getAttributeName(int index) {
        return text(field(index, 1));
    }

    @Override
    public int getAttributeNameResource(int index) {
        return field(index, 2);
    }

    @Override
    public String getAttributeValue(int index) {
        int text = field(index, 3);
        if (text >= 0) {
            return text(text);
        }
        int kind = field(index, 4);
        return kind == TypedValue.TYPE_STRING ? text(field(index, 5)) : TypedValue.coerceToString(kind,
                field(index, 5));
    }

    private int find(String space, String name) {
        for (int i = 0; i < getAttributeCount(); i++) {
            if (name.equals(getAttributeName(i)) && (space == null || space.isEmpty() ? field(i, 0) < 0
                    : space.equals(text(field(i, 0))))) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public String getAttributeValue(String space, String name) {
        int index = find(space, name);
        return index < 0 ? null : getAttributeValue(index);
    }

    @Override
    public int getAttributeListValue(int index, String[] options, int fallback) {
        int data = field(index, 5);
        if (field(index, 4) == TypedValue.TYPE_STRING) {
            int found = java.util.Arrays.asList(options).indexOf(text(data));
            return found < 0 ? fallback : found;
        }
        return data;
    }

    @Override
    public boolean getAttributeBooleanValue(int index, boolean fallback) {
        return isNumber(index) ? field(index, 5) != 0 : fallback;
    }

    private boolean isNumber(int index) {
        int kind = field(index, 4);
        return kind >= TypedValue.TYPE_FIRST_INT && kind <= TypedValue.TYPE_LAST_INT;
    }

    @Override
    public int getAttributeResourceValue(int index, int fallback) {
        int kind = field(index, 4);
        return kind == TypedValue.TYPE_REFERENCE || kind == 7 ? field(index, 5) : fallback;
    }

    @Override
    public int getAttributeIntValue(int index, int fallback) {
        return isNumber(index) ? field(index, 5) : fallback;
    }

    @Override
    public int getAttributeUnsignedIntValue(int index, int fallback) {
        return getAttributeIntValue(index, fallback);
    }

    @Override
    public float getAttributeFloatValue(int index, float fallback) {
        return field(index, 4) == TypedValue.TYPE_FLOAT ? Float.intBitsToFloat(field(index, 5)) : fallback;
    }

    @Override
    public int getAttributeListValue(String space, String name, String[] options, int fallback) {
        int index = find(space, name);
        return index < 0 ? fallback : getAttributeListValue(index, options, fallback);
    }

    @Override
    public boolean getAttributeBooleanValue(String space, String name, boolean fallback) {
        int index = find(space, name);
        return index < 0 ? fallback : getAttributeBooleanValue(index, fallback);
    }

    @Override
    public int getAttributeResourceValue(String space, String name, int fallback) {
        int index = find(space, name);
        return index < 0 ? fallback : getAttributeResourceValue(index, fallback);
    }

    @Override
    public int getAttributeIntValue(String space, String name, int fallback) {
        int index = find(space, name);
        return index < 0 ? fallback : getAttributeIntValue(index, fallback);
    }

    @Override
    public int getAttributeUnsignedIntValue(String space, String name, int fallback) {
        return getAttributeIntValue(space, name, fallback);
    }

    @Override
    public float getAttributeFloatValue(String space, String name, float fallback) {
        int index = find(space, name);
        return index < 0 ? fallback : getAttributeFloatValue(index, fallback);
    }

    @Override
    public String getIdAttribute() {
        return getAttributeValue(null, "id");
    }

    @Override
    public String getClassAttribute() {
        return getAttributeValue(null, "class");
    }

    @Override
    public int getIdAttributeResourceValue(int fallback) {
        return getAttributeResourceValue(null, "id", fallback);
    }

    @Override
    public int getStyleAttribute() {
        int index = styleAttribute();
        return index < 0 ? 0 : getAttributeResourceValue(index, 0);
    }
}
