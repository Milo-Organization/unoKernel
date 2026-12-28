package android.util;

public interface AttributeSet {
    int getAttributeCount();

    default String getAttributeNamespace(int index) {
        return null;
    }

    String getAttributeName(int index);

    String getAttributeValue(int index);

    String getAttributeValue(String space, String name);

    String getPositionDescription();

    int getAttributeNameResource(int index);

    int getAttributeListValue(String space, String name, String[] options, int fallback);

    boolean getAttributeBooleanValue(String space, String name, boolean fallback);

    int getAttributeResourceValue(String space, String name, int fallback);

    int getAttributeIntValue(String space, String name, int fallback);

    int getAttributeUnsignedIntValue(String space, String name, int fallback);

    float getAttributeFloatValue(String space, String name, float fallback);

    int getAttributeListValue(int index, String[] options, int fallback);

    boolean getAttributeBooleanValue(int index, boolean fallback);

    int getAttributeResourceValue(int index, int fallback);

    int getAttributeIntValue(int index, int fallback);

    int getAttributeUnsignedIntValue(int index, int fallback);

    float getAttributeFloatValue(int index, float fallback);

    String getIdAttribute();

    String getClassAttribute();

    int getIdAttributeResourceValue(int fallback);

    int getStyleAttribute();
}
