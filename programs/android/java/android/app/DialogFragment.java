package android.app;

import android.content.DialogInterface;
import android.os.Bundle;
import android.view.LayoutInflater;

@Deprecated
public class DialogFragment extends Fragment implements DialogInterface.OnCancelListener,
        DialogInterface.OnDismissListener {
    public static final int STYLE_NORMAL = 0;
    public static final int STYLE_NO_TITLE = 1;
    public static final int STYLE_NO_FRAME = 2;
    public static final int STYLE_NO_INPUT = 3;

    private int style = STYLE_NORMAL;
    private int theme;
    private boolean isCancelable = true;
    private boolean isShown = true;
    private boolean isDismissed;
    private Dialog dialog;

    public void setStyle(int style, int theme) {
        this.style = style;
        if (theme != 0) {
            this.theme = theme;
        }
    }

    public void show(FragmentManager manager, String tag) {
        isDismissed = false;
        manager.beginTransaction().add(this, tag).commit();
    }

    public int show(FragmentTransaction transaction, String tag) {
        isDismissed = false;
        return transaction.add(this, tag).commit();
    }

    public void dismiss() {
        if (!isDismissed) {
            isDismissed = true;
            if (dialog != null) {
                dialog.dismiss();
            }
            if (manager != null) {
                manager.beginTransaction().remove(this).commit();
            }
        }
    }

    public void dismissAllowingStateLoss() {
        dismiss();
    }

    public Dialog getDialog() {
        return dialog;
    }

    public int getTheme() {
        return theme;
    }

    public void setCancelable(boolean isCancelable) {
        this.isCancelable = isCancelable;
        if (dialog != null) {
            dialog.setCancelable(isCancelable);
        }
    }

    public boolean isCancelable() {
        return isCancelable;
    }

    public void setShowsDialog(boolean isShown) {
        this.isShown = isShown;
    }

    public boolean getShowsDialog() {
        return isShown;
    }

    public Dialog onCreateDialog(Bundle saved) {
        return new Dialog(activity, theme);
    }

    @Override
    public LayoutInflater onGetLayoutInflater(Bundle saved) {
        if (!isShown || containerId != 0) {
            isShown = false;
            return super.onGetLayoutInflater(saved);
        }
        dialog = onCreateDialog(saved);
        if (style != STYLE_NORMAL) {
            dialog.requestWindowFeature(android.view.Window.FEATURE_NO_TITLE);
        }
        return dialog.getLayoutInflater();
    }

    @Override
    public void onActivityCreated(Bundle saved) {
        super.onActivityCreated(saved);
        if (dialog != null) {
            if (view != null) {
                dialog.setContentView(view);
            }
            dialog.setOwnerActivity(activity);
            dialog.setCancelable(isCancelable);
            dialog.setOnCancelListener(this);
            dialog.setOnDismissListener(this);
        }
    }

    @Override
    public void onStart() {
        super.onStart();
        if (dialog != null && !isDismissed) {
            dialog.show();
        }
    }

    @Override
    public void onStop() {
        super.onStop();
        if (dialog != null) {
            dialog.hide();
        }
    }

    @Override
    public void onDestroyView() {
        super.onDestroyView();
        if (dialog != null) {
            boolean wasDismissed = isDismissed;
            isDismissed = true;
            dialog.setOnDismissListener(wasDismissed ? this : null);
            dialog.dismiss();
            dialog = null;
        }
    }

    @Override
    public void onCancel(DialogInterface dialog) {
    }

    @Override
    public void onDismiss(DialogInterface dialog) {
        if (!isDismissed) {
            dismiss();
        }
    }
}
