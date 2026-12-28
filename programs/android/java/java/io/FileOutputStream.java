package java.io;

/** Writes the whole file whenever it gets flushed or closed. */
public class FileOutputStream extends ByteArrayOutputStream {
    private final File file;
    private int written;

    public FileOutputStream(File file) throws FileNotFoundException {
        this(file, false);
    }

    public FileOutputStream(String path) throws FileNotFoundException {
        this(new File(path), false);
    }

    public FileOutputStream(String path, boolean appends) throws FileNotFoundException {
        this(new File(path), appends);
    }

    public FileOutputStream(File file, boolean appends) throws FileNotFoundException {
        this.file = file;
        byte[] old = appends ? Disk.read(file.getAbsolutePath()) : null;
        if (old != null) {
            buf = old;
            count = old.length;
            written = count;
        } else if (!Disk.write(file.getAbsolutePath(), buf, 0)) {
            throw new FileNotFoundException(file.getPath() + ": open failed");
        }
    }

    @Override
    public synchronized void flush() throws IOException {
        if (written != count) {
            if (!Disk.write(file.getAbsolutePath(), buf, count)) {
                throw new IOException(file.getPath() + ": write failed");
            }
            written = count;
        }
    }

    public final FileDescriptor getFD() {
        return new FileDescriptor(file);
    }

    @Override
    public void close() {
        try {
            flush();
        } catch (IOException error) {
            throw new UncheckedIOException(error);
        }
    }
}
