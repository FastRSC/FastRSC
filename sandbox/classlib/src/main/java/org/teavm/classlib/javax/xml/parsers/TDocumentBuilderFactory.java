package org.teavm.classlib.javax.xml.parsers;

/** {@code javax.xml.parsers.DocumentBuilderFactory}: every builder the same non-validating one, which loads no DTD. */
public class TDocumentBuilderFactory {
    public static TDocumentBuilderFactory newInstance() {
        return new TDocumentBuilderFactory();
    }

    public void setFeature(String name, boolean value) {}

    public void setExpandEntityReferences(boolean value) {}

    public TDocumentBuilder newDocumentBuilder() {
        return new TDocumentBuilder();
    }
}
