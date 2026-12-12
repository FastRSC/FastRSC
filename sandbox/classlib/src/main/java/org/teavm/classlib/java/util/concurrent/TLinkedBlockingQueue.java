// Added for fastrsc's WebAssembly world: the part of the JDK class fastrsc calls, for TeaVM's green threads.
package org.teavm.classlib.java.util.concurrent;

import java.util.AbstractQueue;
import java.util.ArrayDeque;
import java.util.Collection;
import java.util.Iterator;

public class TLinkedBlockingQueue<E> extends AbstractQueue<E> {
    private final ArrayDeque<E> queue = new ArrayDeque<>();

    public TLinkedBlockingQueue() {
    }

    public TLinkedBlockingQueue(int capacity) {
    }

    @Override
    public synchronized boolean offer(E e) {
        queue.offer(e);
        notifyAll();
        return true;
    }

    public void put(E e) {
        offer(e);
    }

    public synchronized E take() throws InterruptedException {
        while (queue.isEmpty()) {
            wait();
        }
        return queue.poll();
    }

    public synchronized E poll(long timeout, java.util.concurrent.TimeUnit unit) throws InterruptedException {
        long deadline = System.currentTimeMillis() + unit.toMillis(timeout);
        while (queue.isEmpty()) {
            long left = deadline - System.currentTimeMillis();
            if (left <= 0) {
                return null;
            }
            wait(left);
        }
        return queue.poll();
    }

    @Override
    public synchronized E poll() {
        return queue.poll();
    }

    @Override
    public synchronized E peek() {
        return queue.peek();
    }

    @Override
    public synchronized int size() {
        return queue.size();
    }

    public synchronized int drainTo(Collection<? super E> c) {
        int n = queue.size();
        c.addAll(queue);
        queue.clear();
        return n;
    }

    @Override
    public Iterator<E> iterator() {
        return queue.iterator();
    }
}
