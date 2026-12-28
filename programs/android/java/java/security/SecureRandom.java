package java.security;

import java.util.Random;

public class SecureRandom extends Random {
    public SecureRandom() {
        super(0);
    }

    @Override
    protected native int next(int bits);
}
