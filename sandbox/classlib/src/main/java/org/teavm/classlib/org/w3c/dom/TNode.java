package org.teavm.classlib.org.w3c.dom;

/** {@code org.w3c.dom.Node}: what a walk of a parsed document's elements and their text asks of it. */
public interface TNode {
    TNode getFirstChild();

    TNode getNextSibling();

    String getTextContent();
}
