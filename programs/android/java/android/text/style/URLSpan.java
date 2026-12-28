package android.text.style;

import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import android.view.View;

public class URLSpan extends ClickableSpan {
    private final String address;

    public URLSpan(String address) {
        this.address = address;
    }

    public String getURL() {
        return address;
    }

    @Override
    public void onClick(View view) {
        try {
            view.getContext().startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(address)));
        } catch (ActivityNotFoundException error) {
            android.util.Log.w("URLSpan", "Nothing can open " + address);
        }
    }
}
