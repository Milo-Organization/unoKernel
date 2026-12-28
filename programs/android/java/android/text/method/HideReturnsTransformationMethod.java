package android.text.method;

public class HideReturnsTransformationMethod extends ReplacementTransformationMethod {
    private static final HideReturnsTransformationMethod ONE = new HideReturnsTransformationMethod();

    public static HideReturnsTransformationMethod getInstance() {
        return ONE;
    }

    @Override
    protected char[] getOriginal() {
        return new char[] {'\r'};
    }

    @Override
    protected char[] getReplacement() {
        return new char[] {'\uFEFF'};
    }
}
