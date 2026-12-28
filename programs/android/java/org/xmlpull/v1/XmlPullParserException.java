package org.xmlpull.v1;

public class XmlPullParserException extends Exception {
    private int line = -1;

    public XmlPullParserException(String message) {
        super(message);
    }

    public XmlPullParserException(String message, XmlPullParser parser, Throwable cause) {
        super(message + (parser == null ? "" : " (position:" + parser.getPositionDescription() + ")"), cause);
        line = parser == null ? -1 : parser.getLineNumber();
    }

    public int getLineNumber() {
        return line;
    }
}
