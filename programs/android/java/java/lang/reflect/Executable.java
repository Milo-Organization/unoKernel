package java.lang.reflect;

public abstract class Executable extends AccessibleObject implements Member {
    Class<?>[] inputs;

    public String getName() {
        return name;
    }

    public Class<?>[] getParameterTypes() {
        return inputs.clone();
    }

    public int getParameterCount() {
        return inputs.length;
    }

    final String start() {
        String words = Modifier.toString(flags & 0xd3f);
        return words.isEmpty() ? "" : words + " ";
    }

    final String end() {
        StringBuilder text = new StringBuilder("(");
        for (int i = 0; i < inputs.length; i++) {
            text.append(i == 0 ? "" : ",").append(inputs[i].getTypeName());
        }
        return text.append(')').toString();
    }

    public boolean isVarArgs() {
        return (flags & 0x80) != 0;
    }
}
