package android.text.method;

import android.text.Editable;
import android.view.KeyEvent;
import android.view.View;

public abstract class BaseKeyListener implements KeyListener {
    @Override
    public boolean onKeyDown(View view, Editable text, int code, KeyEvent event) {
        return false;
    }

    @Override
    public boolean onKeyUp(View view, Editable text, int code, KeyEvent event) {
        return false;
    }

    @Override
    public boolean onKeyOther(View view, Editable text, KeyEvent event) {
        return false;
    }

    @Override
    public void clearMetaKeyState(View view, Editable text, int states) {
    }
}
