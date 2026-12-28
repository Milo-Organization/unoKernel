package uno;

import android.content.res.Resources;
import android.util.DisplayMetrics;
import android.util.TypedValue;

/** Turns the numbers that `Packed` gives for a value into what they mean. */
public final class Values {
    /** Values with this source have their texts in the XML file that they are in. */
    public static final int OWN = 2;

    private Values() {
    }

    public static String text(int[] numbers, int at, XmlFile file) {
        int kind = numbers[at + Packed.KIND];
        int data = numbers[at + Packed.DATA];
        if (kind == TypedValue.TYPE_STRING) {
            int source = numbers[at + Packed.SOURCE];
            return source == OWN ? file.text(data) : Packed.text(source, data);
        }
        return TypedValue.coerceToString(kind, data);
    }

    public static boolean isColor(int kind) {
        return kind >= TypedValue.TYPE_FIRST_INT && kind <= TypedValue.TYPE_LAST_INT;
    }

    public static float dimension(int kind, int data, DisplayMetrics metrics) {
        return kind == TypedValue.TYPE_DIMENSION ? TypedValue.complexToDimension(data, metrics)
                : kind == TypedValue.TYPE_FLOAT ? Float.intBitsToFloat(data) : data;
    }

    public static void fill(TypedValue result, int[] numbers, int at, XmlFile file) {
        result.type = numbers[at + Packed.KIND];
        result.data = numbers[at + Packed.DATA];
        result.assetCookie = numbers[at + Packed.SOURCE];
        result.resourceId = numbers[at + Packed.RESOURCE];
        result.density = numbers[at + Packed.DENSITY];
        result.string = result.type == TypedValue.TYPE_STRING ? text(numbers, at, file) : null;
    }

    /** A value, or an error if there is none. */
    public static int[] find(int id, Resources.Theme theme) {
        int[] value = Packed.value(id, theme == null ? null : theme.numbers());
        if (value[Packed.KIND] == TypedValue.TYPE_NULL && value[Packed.DATA] == 0 && id != 0x0106000D) {
            throw new Resources.NotFoundException("Resource ID #0x" + Integer.toHexString(id));
        }
        return value;
    }
}
