package fastrsc.content.api.util.rsc;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

/** Upstream's address checks (StringUtil.java:228-248), which the IP ban and mute commands take a literal by. */
class StringUtilTest {

    @Test
    void anIpv4AddressIsFourOctetsOfAtMost255() {
        assertTrue(StringUtil.isIPv4Address("10.1.2.3"));
        assertTrue(StringUtil.isIPv4Address("255.255.255.255"));
        assertTrue(StringUtil.isIPv4Address("01.002.0.9"));
        assertFalse(StringUtil.isIPv4Address("256.1.1.1"));
        assertFalse(StringUtil.isIPv4Address("1.2.3"));
        assertFalse(StringUtil.isIPv4Address("1.2.3.4.5"));
        assertFalse(StringUtil.isIPv4Address("0001.2.3.4"));
        assertFalse(StringUtil.isIPv4Address("a.b.c.d"));
        assertFalse(StringUtil.isIPv4Address("zezima"));
    }

    @Test
    void anIpv6AddressIsEightGroupsOrOneDoubleColon() {
        assertTrue(StringUtil.isIPv6Address("2001:0db8:0000:0000:0000:ff00:0042:8329"));
        assertTrue(StringUtil.isIPv6Address("2001:db8::1"));
        assertTrue(StringUtil.isIPv6Address("::1"));
        assertTrue(StringUtil.isIPv6Address("fe80::"));
        assertTrue(StringUtil.isIPv6Address("::"));
        assertFalse(StringUtil.isIPv6Address("2001:db8:1"));
        assertFalse(StringUtil.isIPv6Address("2001::db8::1"));
        assertFalse(StringUtil.isIPv6Address("12345::1"));
        assertFalse(StringUtil.isIPv6Address("::ffff:10.1.2.3"));
        assertFalse(StringUtil.isIPv6Address("10.1.2.3"));
    }
}
