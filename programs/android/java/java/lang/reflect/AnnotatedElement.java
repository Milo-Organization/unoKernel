package java.lang.reflect;

import java.lang.annotation.Annotation;

public interface AnnotatedElement {
    default <A extends Annotation> A getAnnotation(Class<A> kind) {
        return null;
    }

    default boolean isAnnotationPresent(Class<? extends Annotation> kind) {
        return false;
    }

    default Annotation[] getAnnotations() {
        return new Annotation[0];
    }
}
