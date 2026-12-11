package com.acme.sample;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class SampleApplicationTest {

    @Test
    void hello_passes() {
        assertEquals("hello", new SampleApplication().hello());
    }

    /** Fails on purpose: the Editor's tests read this failure (expected 201, actual 200). */
    @Test
    void status_fails_on_purpose() {
        assertEquals(201, 200);
    }
}
