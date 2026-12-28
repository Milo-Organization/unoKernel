package android.content.pm;

public class Signature {
    private final byte[] data;

    public Signature(byte[] data) {
        this.data = data.clone();
    }

    public byte[] toByteArray() {
        return data.clone();
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof Signature && java.util.Arrays.equals(((Signature) other).data, data);
    }

    @Override
    public int hashCode() {
        return java.util.Arrays.hashCode(data);
    }
}
