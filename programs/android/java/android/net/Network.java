package android.net;

public class Network {
    @Override
    public boolean equals(Object other) {
        return other instanceof Network;
    }

    @Override
    public int hashCode() {
        return 1;
    }
}
