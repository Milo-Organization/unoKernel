package android.text.method;

public class SingleLineTransformationMethod extends ReplacementTransformationMethod {
    private static final SingleLineTransformationMethod ONE = new SingleLineTransformationMethod();

    public static SingleLineTransformationMethod getInstance() {
        return ONE;
    }

    @Override
    protected char[] getOriginal() {
        return new char[] {'\n', '\r'};
    }

    @Override
    protected char[] getReplacement() {
        return new char[] {' ', '\uFEFF'};
    }

    @Override
    public CharSequence getTransformation(CharSequence text, android.view.View view) {
        return text.toString().indexOf('\n') < 0 ? text : super.getTransformation(text, view);
    }
}
