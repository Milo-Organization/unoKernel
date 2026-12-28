package android.content.res;

import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.util.TypedValue;
import uno.Packed;
import uno.Values;

public class TypedArray implements AutoCloseable {
    private final Resources resources;
    private final Resources.Theme theme;
    /** Five for each, like `Packed` returns them. */
    private final int[] numbers;
    private final uno.XmlFile file;
    private int[] found;

    TypedArray(Resources resources, Resources.Theme theme, int[] numbers, uno.XmlFile file) {
        this.resources = resources;
        this.theme = theme;
        this.numbers = numbers;
        this.file = file;
    }

    public int length() {
        return numbers.length / Packed.VALUE_SIZE;
    }

    private int[] found() {
        if (found == null) {
            int count = 0;
            int[] all = new int[length()];
            for (int i = 0; i < all.length; i++) {
                if (hasValue(i)) {
                    all[count++] = i;
                }
            }
            found = java.util.Arrays.copyOf(all, count);
        }
        return found;
    }

    public int getIndexCount() {
        return found().length;
    }

    public int getIndex(int at) {
        return found()[at];
    }

    public Resources getResources() {
        return resources;
    }

    private int kind(int index) {
        return numbers[index * Packed.VALUE_SIZE];
    }

    private int data(int index) {
        return numbers[index * Packed.VALUE_SIZE + Packed.DATA];
    }

    private int resource(int index) {
        return numbers[index * Packed.VALUE_SIZE + Packed.RESOURCE];
    }

    public boolean hasValue(int index) {
        return index < length() && kind(index) != TypedValue.TYPE_NULL;
    }

    public boolean hasValueOrEmpty(int index) {
        return hasValue(index) || data(index) == TypedValue.DATA_NULL_EMPTY;
    }

    public int getType(int index) {
        return kind(index);
    }

    public int getSourceResourceId(int index, int fallback) {
        return fallback;
    }

    public int getChangingConfigurations() {
        return 0;
    }

    public String getPositionDescription() {
        return file == null ? "<internal>" : file.getPositionDescription();
    }

    public CharSequence getText(int index) {
        return getString(index);
    }

    public String getString(int index) {
        return hasValue(index) ? Values.text(numbers, index * Packed.VALUE_SIZE, file) : null;
    }

    public String getNonResourceString(int index) {
        return kind(index) == TypedValue.TYPE_STRING && resource(index) == 0 ? getString(index) : null;
    }

    public boolean getBoolean(int index, boolean fallback) {
        if (!hasValue(index)) {
            return fallback;
        }
        return kind(index) == TypedValue.TYPE_STRING ? "true".equals(getString(index)) : data(index) != 0;
    }

    public int getInt(int index, int fallback) {
        int kind = kind(index);
        if (kind >= TypedValue.TYPE_FIRST_INT && kind <= TypedValue.TYPE_LAST_INT) {
            return data(index);
        }
        if (kind == TypedValue.TYPE_FLOAT) {
            return (int) Float.intBitsToFloat(data(index));
        }
        if (kind == TypedValue.TYPE_STRING) {
            try {
                return Integer.decode(getString(index));
            } catch (NumberFormatException error) {
                return fallback;
            }
        }
        return fallback;
    }

    public int getInteger(int index, int fallback) {
        if (!hasValue(index)) {
            return fallback;
        }
        if (!Values.isColor(kind(index))) {
            throw new UnsupportedOperationException("Can't convert value at index " + index + " to integer");
        }
        return data(index);
    }

    public float getFloat(int index, float fallback) {
        int kind = kind(index);
        if (kind == TypedValue.TYPE_FLOAT) {
            return Float.intBitsToFloat(data(index));
        }
        if (kind == TypedValue.TYPE_DIMENSION) {
            return getDimension(index, fallback);
        }
        if (kind == TypedValue.TYPE_STRING) {
            try {
                return Float.parseFloat(getString(index));
            } catch (NumberFormatException error) {
                return fallback;
            }
        }
        return Values.isColor(kind) ? data(index) : fallback;
    }

    public int getColor(int index, int fallback) {
        int kind = kind(index);
        if (Values.isColor(kind)) {
            return data(index);
        }
        if (kind == TypedValue.TYPE_STRING) {
            ColorStateList list = getColorStateList(index);
            return list == null ? fallback : list.getDefaultColor();
        }
        return fallback;
    }

    public ColorStateList getColorStateList(int index) {
        if (!hasValue(index)) {
            return null;
        }
        if (Values.isColor(kind(index))) {
            return ColorStateList.valueOf(data(index));
        }
        return kind(index) == TypedValue.TYPE_STRING ? resources.loadColors(value(index), theme) : null;
    }

    private int[] value(int index) {
        int start = index * Packed.VALUE_SIZE;
        return java.util.Arrays.copyOfRange(numbers, start, start + Packed.VALUE_SIZE);
    }

    public float getDimension(int index, float fallback) {
        int kind = kind(index);
        if (kind != TypedValue.TYPE_DIMENSION && kind != TypedValue.TYPE_FLOAT && !Values.isColor(kind)) {
            return fallback;
        }
        return Values.dimension(kind, data(index), resources.getDisplayMetrics());
    }

    public int getDimensionPixelOffset(int index, int fallback) {
        return (int) getDimension(index, fallback);
    }

    public int getDimensionPixelSize(int index, int fallback) {
        if (kind(index) == TypedValue.TYPE_DIMENSION) {
            return TypedValue.complexToDimensionPixelSize(data(index), resources.getDisplayMetrics());
        }
        return (int) getDimension(index, fallback);
    }

    public int getLayoutDimension(int index, String name) {
        if (!hasValue(index)) {
            throw new UnsupportedOperationException(getPositionDescription() + ": You must supply a " + name
                    + " attribute.");
        }
        return getLayoutDimension(index, 0);
    }

    public int getLayoutDimension(int index, int fallback) {
        return Values.isColor(kind(index)) ? data(index) : getDimensionPixelSize(index, fallback);
    }

    public float getFraction(int index, int base, int parentBase, float fallback) {
        return kind(index) == TypedValue.TYPE_FRACTION ? TypedValue.complexToFraction(data(index), base, parentBase)
                : fallback;
    }

    public int getResourceId(int index, int fallback) {
        return index < length() && resource(index) != 0 ? resource(index) : fallback;
    }

    public int getThemeAttributeId(int index, int fallback) {
        return fallback;
    }

    public Drawable getDrawable(int index) {
        return hasValue(index) ? resources.loadDrawable(value(index), theme, file) : null;
    }

    public Typeface getFont(int index) {
        String name = getString(index);
        return name == null ? null : Typeface.create(name, 0);
    }

    public CharSequence[] getTextArray(int index) {
        int id = getResourceId(index, 0);
        return id == 0 ? null : resources.getTextArray(id);
    }

    public boolean getValue(int index, TypedValue result) {
        Values.fill(result, numbers, index * Packed.VALUE_SIZE, file);
        return result.type != TypedValue.TYPE_NULL;
    }

    public TypedValue peekValue(int index) {
        TypedValue result = new TypedValue();
        return getValue(index, result) ? result : null;
    }

    public void recycle() {
    }

    @Override
    public void close() {
    }
}
