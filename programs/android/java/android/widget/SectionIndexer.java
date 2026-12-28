package android.widget;

public interface SectionIndexer {
    Object[] getSections();

    int getPositionForSection(int section);

    int getSectionForPosition(int position);
}
