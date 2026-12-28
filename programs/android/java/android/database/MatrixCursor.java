package android.database;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class MatrixCursor extends AbstractCursor {
    public class RowBuilder {
        private final Object[] row;
        private int next;

        RowBuilder(Object[] row) {
            this.row = row;
        }

        public RowBuilder add(Object value) {
            if (next == row.length) {
                throw new CursorIndexOutOfBoundsException("No more columns left.");
            }
            row[next++] = value;
            return this;
        }

        public RowBuilder add(String name, Object value) {
            int column = getColumnIndex(name);
            if (column >= 0) {
                row[column] = value;
            }
            return this;
        }
    }

    private final String[] names;
    private final List<Object[]> rows = new ArrayList<>();

    public MatrixCursor(String[] names, int room) {
        this(names);
    }

    public MatrixCursor(String[] names) {
        this.names = names;
    }

    public RowBuilder newRow() {
        Object[] row = new Object[names.length];
        rows.add(row);
        return new RowBuilder(row);
    }

    public void addRow(Object[] values) {
        if (values.length != names.length) {
            throw new IllegalArgumentException("columnNames.length = " + names.length + ", columnValues.length = "
                    + values.length);
        }
        rows.add(Arrays.copyOf(values, values.length));
    }

    public void addRow(Iterable<?> values) {
        RowBuilder row = newRow();
        for (Object value : values) {
            row.add(value);
        }
    }

    private Object value(int column) {
        checkPosition();
        return rows.get(mPos)[column];
    }

    private double number(int column) {
        Object value = value(column);
        return value == null ? 0 : value instanceof Number ? ((Number) value).doubleValue()
                : Double.parseDouble(value.toString());
    }

    @Override
    public int getCount() {
        return rows.size();
    }

    @Override
    public String[] getColumnNames() {
        return names;
    }

    @Override
    public String getString(int column) {
        Object value = value(column);
        return value == null ? null : value.toString();
    }

    @Override
    public short getShort(int column) {
        return (short) getLong(column);
    }

    @Override
    public int getInt(int column) {
        return (int) getLong(column);
    }

    @Override
    public long getLong(int column) {
        Object value = value(column);
        return value == null ? 0 : value instanceof Number ? ((Number) value).longValue()
                : Long.parseLong(value.toString());
    }

    @Override
    public float getFloat(int column) {
        return (float) number(column);
    }

    @Override
    public double getDouble(int column) {
        return number(column);
    }

    @Override
    public byte[] getBlob(int column) {
        return (byte[]) value(column);
    }

    @Override
    public int getType(int column) {
        Object value = value(column);
        return value == null ? FIELD_TYPE_NULL : value instanceof byte[] ? FIELD_TYPE_BLOB
                : value instanceof Float || value instanceof Double ? FIELD_TYPE_FLOAT
                : value instanceof Number ? FIELD_TYPE_INTEGER : FIELD_TYPE_STRING;
    }

    @Override
    public boolean isNull(int column) {
        return value(column) == null;
    }
}
