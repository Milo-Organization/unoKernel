package java.text;

public abstract class Format implements java.io.Serializable, Cloneable {
    public abstract StringBuffer format(Object value, StringBuffer to, FieldPosition place);

    public final String format(Object value) {
        return format(value, new StringBuffer(), null).toString();
    }

    @Override
    public Object clone() {
        try {
            return super.clone();
        } catch (CloneNotSupportedException error) {
            throw new IllegalStateException(error);
        }
    }
}
