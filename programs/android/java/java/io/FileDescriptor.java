package java.io;

public final class FileDescriptor {
    final File file;

    public FileDescriptor() {
        this(null);
    }

    FileDescriptor(File file) {
        this.file = file;
    }

    public boolean valid() {
        return file != null;
    }

    public void sync() {
    }
}
