#include "launcher.h"

#include "../mudclient.h"

#ifdef _WIN32
#include <winsock2.h>
#else
#include <sys/socket.h>
#include <unistd.h>
#endif

#define LAUNCHER_TIMEOUT_MS 30000

/* rsc-c's RSA (lib/rsa/rsa-tiny.c) and its login block (packet_stream_put_rsa's
 * 64 bytes) take keys of 512 bits at most. */
#define LAUNCHER_RSA_MAX_HEX 128

static int active;
static int pending;
static char account[USERNAME_LENGTH + 1];
static char token[PASSWORD_LENGTH + 1];

static char host[64];
static int port;
static int websocket;
static int tls;
static char path[256];

static char *trim(char *s) {
    while (*s == ' ' || *s == '\t') {
        s++;
    }

    size_t length = strlen(s);

    while (length > 0 && (s[length - 1] == '\n' || s[length - 1] == '\r' ||
                          s[length - 1] == ' ' || s[length - 1] == '\t')) {
        s[--length] = '\0';
    }

    return s;
}

/* Whether h is a loopback address written out: 127.x.y.z, four decimal parts
 * of at most 255 with no leading zeros, which no resolver looks up. */
static int is_loopback(const char *h) {
    int parts = 0;

    while (parts < 4) {
        int value = 0;
        int digits = 0;

        while (*h >= '0' && *h <= '9') {
            if (digits > 0 && value == 0) {
                return 0;
            }

            value = value * 10 + (*h++ - '0');

            if (++digits > 3 || value > 255) {
                return 0;
            }
        }

        if (digits == 0 || (parts == 0 && value != 127)) {
            return 0;
        }

        parts++;

        if (parts < 4 && *h++ != '.') {
            return 0;
        }
    }

    return *h == '\0';
}

static int starts_with(const char *s, const char *prefix) {
    for (; *prefix != '\0'; s++, prefix++) {
        if (tolower((unsigned char)*s) != *prefix) {
            return 0;
        }
    }

    return 1;
}

/* address into host, port, path and the transport: 0, or -1. */
static int parse_address(const char *address) {
    const char *rest;

    if (starts_with(address, "wss://")) {
        websocket = 1;
        tls = 1;
        rest = address + 6;
    } else if (starts_with(address, "ws://")) {
        websocket = 1;
        rest = address + 5;
    } else if (starts_with(address, "tcp://")) {
        rest = address + 6;
    } else {
        return -1;
    }

    size_t authority = strcspn(rest, "/?#");

    /* no user, IPv6 literal (rsc-c connects over IPv4), query or fragment */
    if (memchr(rest, '@', authority) != NULL ||
        memchr(rest, '[', authority) != NULL || strpbrk(rest, "?#") != NULL) {
        return -1;
    }

    const char *colon = memchr(rest, ':', authority);
    size_t host_length = colon != NULL ? (size_t)(colon - rest) : authority;

    if (host_length == 0 || host_length >= sizeof(host)) {
        return -1;
    }

    memcpy(host, rest, host_length);
    host[host_length] = '\0';

    if (colon != NULL) {
        const char *digit = colon + 1;

        if (digit == rest + authority) {
            return -1;
        }

        port = 0;

        for (; digit < rest + authority; digit++) {
            if (*digit < '0' || *digit > '9' || port > 65535) {
                return -1;
            }

            port = port * 10 + (*digit - '0');
        }
    } else if (websocket) {
        port = tls ? 443 : 80;
    } else {
        return -1;
    }

    if (port <= 0 || port > 65535) {
        return -1;
    }

    const char *rest_path = rest + authority;

    if (*rest_path == '\0') {
        rest_path = "/";
    } else if (*rest_path != '/' ||
               (!websocket && strcmp(rest_path, "/") != 0)) {
        return -1;
    }

    if (strlen(rest_path) >= sizeof(path)) {
        return -1;
    }

    strcpy(path, rest_path);
    return 0;
}

/* A decimal number as hex of an even length, as rsa_init reads it. */
static int decimal_to_hex(const char *decimal, char *hex, size_t hex_size) {
    size_t length = strlen(decimal);
    unsigned char digits[512];
    char reversed[512];
    size_t count = 0;

    if (length == 0 || length > sizeof(digits)) {
        return -1;
    }

    for (size_t i = 0; i < length; i++) {
        if (decimal[i] < '0' || decimal[i] > '9') {
            return -1;
        }

        digits[i] = decimal[i] - '0';
    }

    size_t start = 0;

    while (start < length) {
        int remainder = 0;

        for (size_t i = start; i < length; i++) {
            int value = remainder * 10 + digits[i];
            digits[i] = value / 16;
            remainder = value % 16;
        }

        if (count >= sizeof(reversed)) {
            return -1;
        }

        reversed[count++] = "0123456789abcdef"[remainder];

        while (start < length && digits[start] == 0) {
            start++;
        }
    }

    if (count == 0) {
        reversed[count++] = '0';
    }

    if (count % 2 == 1) {
        reversed[count++] = '0';
    }

    if (count + 1 > hex_size) {
        return -1;
    }

    for (size_t i = 0; i < count; i++) {
        hex[i] = reversed[count - 1 - i];
    }

    hex[count] = '\0';
    return 0;
}

static void close_socket(int fd) {
#ifdef _WIN32
    closesocket(fd);
#else
    close(fd);
#endif
}

/* length bytes from the connection, waiting for them: 0, or -1. */
static int read_fully(int fd, struct websocket *ws, unsigned char *buffer,
                      int length) {
    int offset = 0;

    while (offset < length) {
        int read = ws != NULL
                       ? websocket_recv(ws, buffer + offset, length - offset)
                       : recv(fd, (char *)buffer + offset, length - offset, 0);

        if (read > 0) {
            offset += read;
        } else if (read == 0) {
            return -1;
        } else if (websocket_wait(fd, 0, LAUNCHER_TIMEOUT_MS) <= 0) {
            return -1;
        }
    }

    return 0;
}

static int next_string(const unsigned char *buffer, int length, int *offset,
                       char *out, size_t out_size) {
    int start = *offset;

    while (*offset < length && buffer[*offset] != '\n') {
        (*offset)++;
    }

    if (*offset >= length) {
        return -1;
    }

    size_t string_length = *offset - start;
    (*offset)++;

    if (out != NULL) {
        if (string_length >= out_size) {
            return -1;
        }

        memcpy(out, buffer + start, string_length);
        out[string_length] = '\0';
    }

    return 0;
}

/*
 * The world's RSA key from its configs: after the 4 bytes a connection is
 * sent, a request of opcode 19 is answered by one packet whose 7th and 8th
 * strings are the exponent and the modulus, in decimal, as Plutonium's -d
 * reads them.
 */
static int read_key(mudclient *mud, char *error, size_t error_size) {
    int fd = websocket_tcp_connect(host, port, !tls, error, error_size);

    if (fd < 0) {
        return -1;
    }

    struct websocket *ws = NULL;

    if (websocket) {
        ws = websocket_open(fd, host, port, path, tls, error, error_size);

        if (ws == NULL) {
            close_socket(fd);
            return -1;
        }
    }

    unsigned char session[4];
    unsigned char request[] = {0, 1, 19};
    unsigned char length_bytes[2];
    unsigned char *configs = NULL;
    int ret = -1;

    if (read_fully(fd, ws, session, sizeof(session)) < 0) {
        snprintf(error, error_size, "%s: no answer", host);
        goto done;
    }

    if ((ws != NULL ? websocket_send(ws, request, sizeof(request))
                    : send(fd, (const char *)request, sizeof(request), 0)) !=
        (int)sizeof(request)) {
        snprintf(error, error_size, "%s: the request could not be sent", host);
        goto done;
    }

    if (read_fully(fd, ws, length_bytes, sizeof(length_bytes)) < 0) {
        snprintf(error, error_size, "%s: no configs", host);
        goto done;
    }

    int length = ((length_bytes[0] << 8) | length_bytes[1]) - 2;

    if (length <= 0) {
        snprintf(error, error_size, "%s: configs of %d bytes", host, length);
        goto done;
    }

    configs = malloc(length);

    if (configs == NULL || read_fully(fd, ws, configs, length) < 0) {
        snprintf(error, error_size, "%s: no configs", host);
        goto done;
    }

    char exponent[512];
    char modulus[512];
    int offset = 0;

    if (next_string(configs, length, &offset, NULL, 0) < 0 ||
        next_string(configs, length, &offset, NULL, 0) < 0 ||
        (offset += 39, next_string(configs, length, &offset, NULL, 0)) < 0 ||
        (offset += 2, next_string(configs, length, &offset, NULL, 0)) < 0 ||
        (offset += 41, next_string(configs, length, &offset, exponent,
                                   sizeof(exponent))) < 0 ||
        next_string(configs, length, &offset, modulus, sizeof(modulus)) < 0 ||
        decimal_to_hex(exponent, mud->rsa_exponent,
                       sizeof(mud->rsa_exponent)) < 0 ||
        decimal_to_hex(modulus, mud->rsa_modulus, sizeof(mud->rsa_modulus)) <
            0) {
        snprintf(error, error_size, "%s: the configs hold no RSA key", host);
        goto done;
    }

    if (strlen(mud->rsa_modulus) > LAUNCHER_RSA_MAX_HEX ||
        strlen(mud->rsa_exponent) > LAUNCHER_RSA_MAX_HEX) {
        snprintf(error, error_size,
                 "%s: the world's RSA key is %d bits; rsc-c takes 512 at most",
                 host, (int)strlen(mud->rsa_modulus) * 4);
        mud->rsa_exponent[0] = '\0';
        mud->rsa_modulus[0] = '\0';
        goto done;
    }

    ret = 0;

done:
    free(configs);
    websocket_free(ws);
    close_socket(fd);
    return ret;
}

int launcher_read(mudclient *mud, FILE *in) {
    char line[1024];
    char address[512] = {0};

#ifdef _WIN32
    WSADATA wsa_data = {0};
    WSAStartup(MAKEWORD(2, 2), &wsa_data);
#endif

    while (fgets(line, sizeof(line), in) != NULL) {
        char *eq = strchr(line, '=');

        if (eq == NULL || eq == line) {
            continue;
        }

        *eq = '\0';

        char *key = trim(line);
        char *value = trim(eq + 1);

        if (strcmp(key, "address") == 0 && strlen(value) < sizeof(address)) {
            strcpy(address, value);
        } else if (strcmp(key, "account") == 0 &&
                   strlen(value) < sizeof(account)) {
            strcpy(account, value);
        } else if (strcmp(key, "token") == 0 &&
                   strlen(value) < sizeof(token)) {
            strcpy(token, value);
        }
    }

    if (address[0] == '\0' || account[0] == '\0' || token[0] == '\0') {
        fprintf(stderr,
                "The launcher's login lacks its address, account or token\n");
        return -1;
    }

    if (parse_address(address) < 0) {
        fprintf(stderr, "Not a ws://, wss:// or tcp:// address: %s\n",
                address);
        return -1;
    }

    /* the token and the world's RSA key cross the network in the clear
     * without TLS */
    if (!tls && !is_loopback(host)) {
        fprintf(stderr,
                "Refused: %s is not wss://; only this machine is reached "
                "without TLS\n",
                address);
        return -1;
    }

    char error[256];

    if (read_key(mud, error, sizeof(error)) < 0) {
        fprintf(stderr, "The world's RSA key could not be read: %s\n", error);
        return -1;
    }

    strcpy(mud->server, host);
    mud->port = port;
    active = 1;
    pending = 1;
    return 0;
}

int launcher_active(void) { return active; }

int launcher_is_plain(mudclient *mud) {
    return active && !tls && strcmp(mud->server, host) == 0 &&
           mud->port == port;
}

int launcher_is_websocket(mudclient *mud) {
    return active && websocket && strcmp(mud->server, host) == 0 &&
           mud->port == port;
}

struct websocket *launcher_websocket(int fd, char *error, size_t error_size) {
    return websocket_open(fd, host, port, path, tls, error, error_size);
}

void launcher_show_login(mudclient *mud) {
    if (!active || mud->panel_login_existing_user == NULL ||
        strcmp(mud->server, host) != 0 || mud->port != port) {
        return;
    }

    mud->login_screen = LOGIN_STAGE_EXISTING;

    panel_update_text(mud->panel_login_existing_user,
                      mud->control_login_status, "");

    if (mud->surface->width < MUD_VANILLA_WIDTH ||
        mud->surface->height < MUD_VANILLA_HEIGHT) {
        panel_update_text(mud->panel_login_existing_user,
                          mud->control_login_status_bottom, "");
    }

    panel_update_text(mud->panel_login_existing_user,
                      mud->control_login_username, account);

    panel_update_text(mud->panel_login_existing_user,
                      mud->control_login_password, token);

    panel_set_focus(mud->panel_login_existing_user,
                    mud->control_login_password);
}

int launcher_login_once(mudclient *mud) {
    if (!pending) {
        return 0;
    }

    pending = 0;
    launcher_show_login(mud);
    strcpy(mud->login_username, account);
    strcpy(mud->login_pass, token);
    mudclient_login(mud, mud->login_username, mud->login_pass, 0);
    return 1;
}
