package org.xmlpull.v1;

import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;

public interface XmlPullParser {
    String NO_NAMESPACE = "";
    int START_DOCUMENT = 0;
    int END_DOCUMENT = 1;
    int START_TAG = 2;
    int END_TAG = 3;
    int TEXT = 4;
    String FEATURE_PROCESS_NAMESPACES = "http://xmlpull.org/v1/doc/features.html#process-namespaces";

    void setFeature(String name, boolean isOn) throws XmlPullParserException;

    boolean getFeature(String name);

    void setInput(Reader reader) throws XmlPullParserException;

    void setInput(InputStream stream, String encoding) throws XmlPullParserException;

    int getDepth();

    int getLineNumber();

    int getColumnNumber();

    String getPositionDescription();

    boolean isWhitespace() throws XmlPullParserException;

    String getText();

    String getNamespace();

    String getName();

    String getPrefix();

    boolean isEmptyElementTag() throws XmlPullParserException;

    int getAttributeCount();

    String getAttributeNamespace(int index);

    String getAttributeName(int index);

    String getAttributePrefix(int index);

    String getAttributeValue(int index);

    String getAttributeValue(String space, String name);

    int getEventType() throws XmlPullParserException;

    int next() throws XmlPullParserException, IOException;

    int nextToken() throws XmlPullParserException, IOException;

    void require(int type, String space, String name) throws XmlPullParserException, IOException;

    String nextText() throws XmlPullParserException, IOException;

    int nextTag() throws XmlPullParserException, IOException;
}
