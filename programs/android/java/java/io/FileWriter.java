package java.io;

public class FileWriter extends OutputStreamWriter {
    public FileWriter(File file) throws IOException {
        super(new FileOutputStream(file));
    }

    public FileWriter(File file, boolean appends) throws IOException {
        super(new FileOutputStream(file, appends));
    }

    public FileWriter(String path) throws IOException {
        super(new FileOutputStream(path));
    }

    public FileWriter(String path, boolean appends) throws IOException {
        super(new FileOutputStream(path, appends));
    }
}
