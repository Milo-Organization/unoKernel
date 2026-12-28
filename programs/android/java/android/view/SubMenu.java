package android.view;

import android.graphics.drawable.Drawable;

public interface SubMenu extends Menu {
    SubMenu setHeaderTitle(int id);

    SubMenu setHeaderTitle(CharSequence title);

    SubMenu setHeaderIcon(int id);

    SubMenu setHeaderIcon(Drawable icon);

    SubMenu setHeaderView(View view);

    void clearHeader();

    SubMenu setIcon(int id);

    SubMenu setIcon(Drawable icon);

    MenuItem getItem();
}
