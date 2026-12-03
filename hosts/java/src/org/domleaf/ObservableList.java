package org.domleaf;

import java.util.*;

/**
 * A mutable sequence whose edits invalidate bound views. Modify a bound list on its application thread.
 *
 * @param <E> Type of element in the list.
 */
public final class ObservableList<E> extends AbstractList<E> {
    private final List<E> data;
    volatile Application application;

    private void verifyMutation() {
        var app = application;
        if (app != null) {
            app.dispatcher().verifyAccess();
            app.active();
        }
    }

    /** Create an empty observable list. */
    public ObservableList() {
        data = new ArrayList<>();
    }

    /**
     * Copy the collection into a new observable list.
     *
     * @param values Initial elements in iteration order.
     */
    public ObservableList(Collection<? extends E> values) {
        data = new ArrayList<>(values);
    }

    /** Number of elements in the list. */
    @Override
    public int size() {
        return data.size();
    }

    /** Return the element at this zero-based index. */
    @Override
    public E get(int i) {
        return data.get(i);
    }

    /** Replace the element and return the previous value. Notify bound views. */
    @Override
    public E set(int i, E value) {
        verifyMutation();
        E old = data.set(i, value);
        changed();
        return old;
    }

    /** Insert the element at this index and notify bound views. */
    @Override
    public void add(int i, E value) {
        verifyMutation();
        data.add(i, value);
        modCount++;
        changed();
    }

    /** Remove and return the element at this index. Notify bound views. */
    @Override
    public E remove(int i) {
        verifyMutation();
        E old = data.remove(i);
        modCount++;
        changed();
        return old;
    }

    private void changed() {
        var app = application;
        if (app != null) app.changed(this, "");
    }
}