package android.text.method;

/** Text fields handle their keys on their own, so this only says that text can be selected. */
public class ArrowKeyMovementMethod extends BaseMovementMethod {
    private static final ArrowKeyMovementMethod ONE = new ArrowKeyMovementMethod();

    public static MovementMethod getInstance() {
        return ONE;
    }

    @Override
    public boolean canSelectArbitrarily() {
        return true;
    }
}
